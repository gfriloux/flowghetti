# Plan : v0.2.0 — Regroupement visuel VPC / externe

> Plan concret suivant le gabarit de [`PROCEDURE_PLANS.md`](PROCEDURE_PLANS.md).
> À relire et valider **avant** d'écrire du code.

**Branche :** `feat/vpc-external-clusters` (depuis `main`). Tout le travail s'y
fait ; `main` reste l'intégration. Le commit signé reste à ta main.

**Type :** rendu + ajout structurel du modèle (zones/groupes), avec câblage
`parse → resolve → build`.

**Objectif :** rendre les flux lisibles en regroupant visuellement les ressources
internes dans un cluster **VPC**, et tous les endpoints externes (CIDR,
prefix-list, références non résolues) dans un cluster **External**, à l'opposé.

**Pourquoi :** aujourd'hui les adresses externes (ex. `0.0.0.0/0`) se retrouvent
éparpillées « dans tous les sens » autour des ressources. Les ressources d'une
instance glowwiththeflow partagent toutes un même `vpc` (les security groups y
sont déclarés) ; matérialiser ce VPC comme une boîte, et opposer le « dehors »,
clarifie la lecture des flux.

**Étage(s) concerné(s) :** `parse`, `resolve`, `build`, `render` (+ `model`).

**Décisions actées (discussion préalable) :**
- Clusters **souples** : deux `subgraph cluster_*` ; `dot` décide du placement.
  En `LR` les externes dérivent d'un côté via le sens des flux — l'opposition
  n'est pas garantie strictement quand il y a de l'egress, et c'est assumé.
- Regroupement **activé par défaut** (feature phare de la v0.2.0, pas de flag).
- Les références **non résolues** (`Unresolved`) vont dans la zone externe.

**Rendu validé sur démo** (`demo/v0.2.0/`, avant/après en `.dot` + `.png`,
fixtures `cidr` et `dalim_cluster`) :
- Cluster VPC : `style="rounded,filled"`, fond bleu pâle, bordure + `fontcolor`
  bleus ; label **`VPC <id>` complet** (ex. `VPC vpc-0cda00644e0506968`) —
  seule info fiable en analyse statique pure.
- Cluster External : `style="rounded,filled"`, fond gris pâle, bordure grise ;
  label `External`.
- Les fills/bordures des clusters viennent de la **palette du `Theme`** (comme
  la légende), pour rester cohérents en `light` comme en `dark`.

**Limites assumées (hors périmètre v0.2.0, à documenter) :**
- Plusieurs instances glowwiththeflow = plusieurs VPC : géré par construction
  (un cluster par `vpc`), mais non couvert par une fixture dédiée.
- Clés de ressources identiques entre modules : `build` fait `res:<key>` et les
  fusionne encore — un même nœud ne peut appartenir qu'à un cluster.

---

## Fichiers touchés

- [ ] `src/model.rs` — concept de groupe/zone (`Group`, `GroupKind`, champs)
- [ ] `src/build/mod.rs` — affectation des nœuds aux groupes
- [ ] `src/render/mod.rs` — émission des `subgraph cluster_*`
- [ ] `src/parse/mod.rs` — extraction explicite de `vpc`
- [ ] `src/resolve/mod.rs` — résolution de `vpc`, rattaché aux ressources
- [ ] `tests/golden/*.dot` — régénérés (Feature A : externes ; Feature B : tous)
- [ ] `DESIGN.md` — table du modèle + nouvelle décision de rendu (#10)
- [ ] `README.md` — mention du regroupement
- [ ] `Cargo.toml` — version `0.2.0`

---

## Feature A — Zone externe (pose le mécanisme de cluster)

Introduit la notion de groupe dans le modèle pivot et le cluster dans le rendu,
en n'utilisant **que** la donnée déjà présente (`NodeKind`) — aucun câblage
amont nécessaire.

### Étape A1 : modèle + build + render + goldens

**Description :**
- `model.rs` :
  - `Graph` gagne `groups: Vec<Group>`.
  - `Node` gagne `group: Option<String>` (l'id du groupe d'appartenance).
  - `struct Group { id: String, label: String, kind: GroupKind }`.
  - `enum GroupKind { External }` (la variante `Vpc` est ajoutée en B3).
- `build.rs` : ranger tout nœud `Cidr` / `PrefixList` / `Unresolved` dans le
  groupe d'id `external` ; n'ajouter la méta `Group { id: "external",
  label: "External", kind: External }` **que** s'il a au moins un membre (les
  fixtures sans externe, ex. `basique`, restent inchangées). Groupes triés par
  id pour le déterminisme.
- `render.rs` : avant les nœuds, émettre pour chaque groupe un
  `subgraph cluster_<id> { label=…; … nœuds membres … }`, puis les nœuds
  hors-groupe, puis les arêtes. Style de cluster repris du patron de la légende
  (`style="rounded,filled"`, `labelloc=t`, `fontsize=12`), fill/bordure/`fontcolor`
  fournis par le `Theme` selon `GroupKind`. External : fond gris pâle, bordure
  grise, label `External`. Membres triés ; clusters dans l'ordre de `groups`.
  Ajouter au `Theme` les paires (fill, border) des zones (`vpc`, `external`),
  comme pour les catégories de nœuds.

**Fichiers :** `src/model.rs`, `src/build/mod.rs`, `src/render/mod.rs`,
`tests/golden/{cidr,prefix_list,module_cidrs}.dot`, `DESIGN.md`.

**Vérification :** `cargo test` + `cargo clippy --all-targets -- -D warnings` ;
**relecture intégrale** du diff des goldens (seuls les fichiers avec externes
changent) ; essai visuel `cargo run -- tests/fixtures/cidr | dot -Tsvg`.

**Commit :** `feat(render): group external endpoints in a cluster`
(modèle + build + render + goldens + DESIGN.md dans le même commit, car le
changement n'est pas vérifiable en plus petits morceaux : un champ que personne
ne peuple ni ne rend ne bouge aucun golden).

> Note : si on préfère un commit de prépa neutre, on peut sortir l'ajout des
> types `Group`/`GroupKind`/champs (`model.rs` seul, sans usage) en un
> `refactor(model): introduce group concept` qui ne change aucun golden. À
> trancher au moment de coder ; par défaut on garde un seul commit logique.

---

## Feature B — Zone VPC (réutilise le mécanisme)

Câble `vpc` à travers le pipeline, puis groupe les ressources. `render` sait
déjà émettre les clusters depuis A.

### Étape B1 : parse — capturer `vpc`

**Description :** ajouter `vpc: Option<Expression>` à `FlowModule` et le
remplir dans `collect_modules` via `attr_expr(&block.body, "vpc")`. La donnée
existe déjà dans `module_args` mais on la veut explicite sur le module.

**Fichiers :** `src/parse/mod.rs`.

**Vérification :** test unitaire (`FlowModule.vpc` peuplé sur une fixture inline)
+ `cargo test`. **Aucun golden** ne change.

**Commit :** `feat(parse): capture the module vpc argument`

### Étape B2 : resolve — résoudre `vpc` et le rattacher aux ressources

**Description :**
- `ResolvedResource` gagne `vpc: Option<String>`.
- `resolve` résout l'expression `vpc` au mieux (littéral `"vpc-…"`, sinon
  `local`/`var` via la cascade existante, sinon `None`) et rattache la valeur à
  chaque ressource issue de cette instance — best-effort, jamais d'erreur
  (invariant 4).

**Fichiers :** `src/resolve/mod.rs`.

**Vérification :** test unitaire (vpc littéral résolu ; vpc absent → `None`) +
`cargo test`. **Aucun golden** ne change (rien ne rend encore le vpc).

**Commit :** `feat(resolve): attach the resolved vpc to resources`

### Étape B3 : build — grouper les ressources par VPC

**Description :**
- `GroupKind` gagne la variante `Vpc`.
- `build` crée, pour chaque `vpc` distinct, un groupe d'id `vpc_<id>`, label
  `VPC <id>` (id complet), `kind: Vpc`, et y affecte les ressources
  correspondantes (`Node.group`). Les ressources sans `vpc` restent hors-groupe.
- `render` style la zone Vpc avec la paire VPC du `Theme` (fond bleu pâle,
  bordure + `fontcolor` bleus), conformément à la démo `demo/v0.2.0/`.
- Ordre déterministe (groupes triés par id).

**Fichiers :** `src/build/mod.rs`, `src/model.rs` (variante `Vpc`),
`tests/golden/*.dot` (tous les cas avec ressources + vpc), `DESIGN.md`.

**Vérification :** `cargo test` + clippy ; **relecture intégrale** du diff des
goldens (chaque fixture porte un `vpc`) ; essai visuel
`cargo run -- tests/fixtures/dalim_cluster | dot -Tsvg`.

**Commit :** `feat(build): group resources into their vpc cluster`
(goldens + DESIGN.md dans le même commit).

---

## Finition

### Étape F1 : version + doc

**Description :** `Cargo.toml` → `version = "0.2.0"` ; note dans `README.md`
(section usage/exemples : le rendu groupe désormais VPC vs externe par défaut).

**Fichiers :** `Cargo.toml`, `Cargo.lock`, `README.md`.

**Vérification :** `just ci`.

**Commit :** `chore: release v0.2.0`

---

## Portes de qualité (finale)

- [ ] `just ci` passe (fmt + clippy + test + build).
- [ ] Tous les goldens à jour et **intentionnels** (diff relu intégralement).
- [ ] `DESIGN.md` à jour (table du modèle : concept de groupe ; décisions de
      rendu : nouveau point #10 clustering VPC/externe) **dans le commit
      concerné**.
- [ ] `README.md` à jour.
- [ ] Commits atomiques et vérifiables isolément.
- [ ] Aucun invariant du `DESIGN.md` enfreint (analyse statique pure, modèle
      découplé, une arête par flux, best-effort, déterminisme, tout testable).

---

## Ordre des commits (récapitulatif)

1. `feat(render): group external endpoints in a cluster` *(Feature A)*
2. `feat(parse): capture the module vpc argument` *(B1)*
3. `feat(resolve): attach the resolved vpc to resources` *(B2)*
4. `feat(build): group resources into their vpc cluster` *(B3)*
5. `chore: release v0.2.0` *(finition)*
