# Plan v0.3.0 — directives `local.flowghetti` (merge + groups)

**Type :** niveau de résolution + build + rendu
**Branche :** `feat/v0.3.0`
**Statut :** Planifié — prêt à exécuter

> Rédigé selon `PROCEDURE_PLANS.md`. Validé contre les invariants de `DESIGN.md`
> avant rédaction (voir § Validation DESIGN).

---

## Objectif

Introduire un bloc de configuration **lu par flowghetti, inerte pour Terraform** :

```hcl
locals {
  flowghetti = {
    merge = {
      prodappnlbheliodb = "prodappnlb"
      prodappnlbstreams = "prodappnlb"
      prodappnlbcompare = "prodappnlb"
      prodappnlbengine  = "prodappnlb"
    }

    groups = {
      "Office" = ["module.cidrs.office"]
      "VPN"    = ["module.cidrs.offices_and_vpn"]
    }
  }
}
```

Il pilote deux comportements :

1. **`merge`** — fusionner plusieurs clés de `ressources` en **un seul nœud**.
   Cas réel : une ressource AWS découpée en 5 (limite de SG rules par security
   group) qui est en fait le même NLB.
2. **`groups`** — ranger des endpoints CIDR dans des **zones nommées** (`Office`,
   `VPN`) au lieu du seul fourre-tout `External`.

## Pourquoi

- Une entité réseau découpée pour contourner une limite AWS doit apparaître
  comme **une** entité dans le graphe.
- Les CIDR référencés (via une variable / un output de module) méritent des zones
  métier ; ce qui n'a pas été nommé (littéraux bruts type `0.0.0.0/0`) reste dans
  `External` — un forçage d'hygiène de déclaration assumé.

## Pourquoi `locals` plutôt qu'un champ inline ou un commentaire

- **Commentaire (`# flowghetti: …`)** : `hcl-rs` (`hcl::parse`) **jette les
  commentaires** ; il faudrait basculer tout le parsing sur `hcl-edit`. Trop
  coûteux et fragile.
- **Champ inline (`flowghetti = { … }` dans une entrée de `ressources`)** :
  ergonomique pour `merge`, mais (a) couplé à un type `var.ressources` permissif
  (casse `terraform plan` si le type est un `object` strict), et surtout (b)
  **inexprimable pour `groups`** — un endpoint comme `module.cidrs.office` n'est
  pas une ressource à toi, il n'y a aucun objet où accrocher un champ. Avoir deux
  surfaces de config différentes serait incohérent.
- **`locals` dédié** : Terraform valide et inerte (un local inutilisé ne produit
  aucun warning), déjà collecté dans le scope par `parse`, n'altère pas l'entrée
  du module, et offre **une seule surface** pour les deux features.

---

## Validation DESIGN

Conforme aux invariants. Points clés :

- **Pas de 5ᵉ étage.** Le merge est de la **déduplication de nœuds** → c'est le
  rôle de `build` (`DESIGN.md` §3 : « C'est ici qu'on déduplique les endpoints »).
- **Le HCL ne fuit pas dans `build`** (invariant #2). `resolve` extrait la config
  en **donnée plate** (`FlowghettiConfig`) ; `build` consomme cette donnée, pas
  du HCL.
- **Best-effort** (invariant #4) : config absente / malformée → comportement
  identique à aujourd'hui, jamais d'erreur fatale.
- **Référence d'origine conservée** (invariant § résolution) : l'affectation aux
  zones nommées se fait par la **référence d'origine** déjà gardée sur l'endpoint.
- **Déterminisme** (invariant #5) : maps triées (`BTreeMap`), résolution de
  conflit de zone par ordre lexical.
- **`groups`** étend `GroupKind` (`Named`) et la palette du `Theme` — additif,
  cohérent avec la décision de rendu #10. Met à jour la liste « Zones livrées ».

---

## Décisions de sémantique (actées)

**merge**
- Self-loops après fusion (flow entre deux morceaux fusionnés) → **droppés**.
- Label du nœud fusionné → le `name` de la **ressource canonique**.
- Cible canonique inexistante → entrée **ignorée + warning** (`eprintln!`), jamais
  d'erreur.
- Chaînes `a → b → c` → résolues **transitivement** vers `c`.
- Les flows parallèles rendus identiques par la fusion sont absorbés par la dédup
  d'arêtes existante de `build`.

**groups**
- Désignation par **référence d'origine uniquement** (les littéraux bruts restent
  dans `External`).
- Un endpoint → **un seul** groupe ; en cas de double déclaration, le premier par
  **ordre lexical** du nom de groupe gagne.
- `External` reste le **bucket résiduel** par défaut.
- **Une seule couleur** partagée par toutes les zones nommées, distincte de `vpc`
  et `external`, déclinée en `light` et `dark`.

---

## Fichiers touchés

- [ ] `src/resolve/mod.rs` — lecteur `local.flowghetti` → `FlowghettiConfig { merge, groups }`
- [ ] `src/build/mod.rs` — application merge + affectation aux zones nommées
- [ ] `src/model.rs` — `GroupKind::Named`
- [ ] `src/render/mod.rs` — palette des zones nommées (light + dark)
- [ ] `src/main.rs` / `src/lib.rs` — câblage config → build
- [ ] `tests/fixtures/merge/main.tf` + `tests/golden/merge.dot`
- [ ] `tests/fixtures/named_groups/main.tf` + `tests/golden/named_groups.dot`
- [ ] `demo/v0.3.0/*.before|after.{dot,png}`
- [ ] `DESIGN.md` (§Zones, décision #10, note résolution config) + `README.md`

---

## Étapes atomiques

### Étape 1 — Fixture + golden merge
**Description :** cas Terraform minimal avec 5 ressources NLB découpées + un
`local.flowghetti.merge`, et des flows exerçant : fusion, flows parallèles
dédupliqués, flow entre deux morceaux (→ self-loop droppé). Golden = état attendu
**après** merge.
**Fichiers :** `tests/fixtures/merge/main.tf`, `tests/golden/merge.dot`
**Vérification :** `cargo test` (échoue tant que le code n'existe pas)
**Commit :** `test(build): add fixture for resource merge`

### Étape 2 — resolve : lecture de `merge`
**Description :** extraire `local.flowghetti.merge` (objet littéral string→string)
en map plate, ajoutée à la sortie de `resolve` via `FlowghettiConfig`. Best-effort.
**Fichiers :** `src/resolve/mod.rs`, `src/lib.rs`/`src/main.rs` (signature)
**Vérification :** `cargo test` + `cargo clippy --all-targets -- -D warnings`
**Commit :** `feat(resolve): read local.flowghetti.merge directives`

### Étape 3 — build : application du merge
**Description :** remap des clés de ressources et des endpoints `Resource(key)`
vers la clé canonique (transitif) ; drop des self-loops ; cible absente → ignorée
+ warning.
**Fichiers :** `src/build/mod.rs`
**Vérification :** `cargo test` (golden `merge` passe) + clippy
**Commit :** `feat(build): merge aliased resources into one node`

### Étape 4 — Fixture + golden named_groups
**Description :** reprendre le cas `module_cidrs` + un `local.flowghetti.groups`
(`module.cidrs.office`→`Office`, `module.cidrs.offices_and_vpn`→`VPN`,
`0.0.0.0/0` reste `External`). Golden = zones nommées attendues.
**Fichiers :** `tests/fixtures/named_groups/main.tf`, `tests/golden/named_groups.dot`
**Vérification :** `cargo test` (échoue)
**Commit :** `test(build): add fixture for named cidr groups`

### Étape 5 — resolve : lecture de `groups`
**Description :** étendre le lecteur de config à `local.flowghetti.groups` (map
`"Nom" → [origines]`).
**Fichiers :** `src/resolve/mod.rs`
**Vérification :** `cargo test` + clippy
**Commit :** `feat(resolve): read local.flowghetti.groups directives`

### Étape 6 — model + build + render : zones nommées
**Description :** ajouter `GroupKind::Named` (un seul commit logique — le variant
doit être traité dans les `match` exhaustifs de `build` et `render`) ; affecter
chaque endpoint externe à sa zone nommée par référence d'origine (un seul groupe,
premier par ordre lexical) ; `External` résiduel ; palette dédiée (light + dark).
**Fichiers :** `src/model.rs`, `src/build/mod.rs`, `src/render/mod.rs`
**Vérification :** `cargo test` (golden `named_groups` passe) + clippy
**Commit :** `feat(build): assign cidr endpoints to named groups`

### Étape 7 — Démo + documentation
**Description :** générer le before/après v0.3.0 des deux cas
(`cargo run -- … | dot -Tpng`), mettre à jour `DESIGN.md` (§Zones, décision #10,
note résolution config) et `README.md`. Doc dans le **même commit**.
**Fichiers :** `demo/v0.3.0/*`, `DESIGN.md`, `README.md`
**Vérification :** `just ci`
**Commit :** `docs: document flowghetti directives with v0.3.0 demo`

---

## Portes de qualité

- [ ] `just ci` passe (via `nix develop --command`)
- [ ] Goldens à jour et intentionnels — **aucun golden existant ne bouge** (les
      fixtures merge / named_groups sont neuves ; la palette `Named` ne touche que
      les zones nommées)
- [ ] `DESIGN.md` / `README.md` synchronisés dans le commit structurel
- [ ] Commits atomiques, signés (par l'auteur — Claude n'exécute pas `git commit`)
