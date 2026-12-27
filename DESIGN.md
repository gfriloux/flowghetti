# DESIGN.md — flowghetti

> Ce document définit l'esprit, la structure et les invariants de flowghetti.
> Avant d'ajouter quoi que ce soit, vérifie que ça s'inscrit ici. Si ce n'est pas le cas, la réponse est non.

---

## Ce qu'est flowghetti

flowghetti est un **outil en ligne de commande** qui lit du code Terraform
consommant le module [glowwiththeflow](../glowwiththeflow) et en produit un
graphe des flux réseau, au choix en **Graphviz (DOT)** ou en **draw.io**.

La source de vérité est le **code Terraform lui-même** : on n'exécute jamais
`terraform`, on n'interroge jamais AWS. flowghetti fait de l'**analyse statique**
des fichiers `.tf` (plus, quand il existe, le cache `.terraform/modules`).

Ce n'est **pas** :
- Un wrapper autour de `terraform plan` / `terraform show -json`
- Un outil qui appelle l'API AWS ou qui a besoin de credentials
- Un moteur de rendu d'images (on émet du DOT ou du draw.io ; c'est `dot` ou la
  CLI draw.io qui rend l'image)
- Un outil qui modifie le code Terraform

L'utilisateur pointe flowghetti sur un **dossier Terraform racine**, et récupère
un schéma de flux réseau, source de vérité = le code.

---

## Le pipeline — les quatre étages

flowghetti est une transformation en quatre étages. Chaque étage a un contrat
d'entrée/sortie clair et est **indépendamment testable**. Rien ne traverse un
étage qui ne devrait pas : le HCL n'entre pas dans le rendu, la syntaxe DOT
n'entre pas dans le parsing.

```
  dossier .tf                                     texte DOT ou draw.io
      │                                                        ▲
      ▼                                                        │
  ┌────────┐     ┌─────────┐     ┌────────────┐     ┌──────────┐
  │ parse  │ ──▶ │ resolve │ ──▶ │ build      │ ──▶ │ render   │
  │ (HCL)  │     │ (refs)  │     │ (modèle)   │     │ (2 form.)│
  └────────┘     └─────────┘     └────────────┘     └──────────┘
```

### 1. `parse` — du HCL vers une structure brute

Lit tous les `*.tf` du dossier racine et les parse avec la crate `hcl`
(`hcl-rs`). Produit une représentation brute : blocs `module`, `locals`,
`variable`, `data`, avec les **expressions non évaluées** (on garde l'AST des
expressions, pas seulement les littéraux — c'est ce qui permet de distinguer
`["0.0.0.0/0"]` d'une référence `module.x.y`).

Cet étage ne connaît **rien** au domaine glowwiththeflow ; il ne fait que
charger du HCL.

### 2. `resolve` — résolution des références

Construit une **portée** (scope) à partir du dossier racine et résout les
expressions au mieux. Voir [Résolution des références](#résolution-des-références).

Entrée : les arguments `ressources` / `flows` du bloc `module` glowwiththeflow,
sous forme d'expressions. Sortie : des valeurs concrètes (chaînes, listes de
CIDR, ports) **plus** la trace de la référence d'origine (pour l'afficher en
description).

### 3. `build` — construction du modèle de domaine

Transforme les flux résolus en **graphe de domaine** : nœuds (ressources +
endpoints externes) et arêtes (flux). C'est ici qu'on déduplique les endpoints,
qu'on fusionne ingress/egress en une seule arête logique, et qu'on normalise
les ports/protocoles. Voir [Le modèle de domaine](#le-modèle-de-domaine).

Cet étage ne connaît **ni** le HCL **ni** le DOT. C'est le cœur stable.

### 4. `render` — émission du DOT ou du draw.io

Sérialise le graphe de domaine dans le format demandé (`--format`). C'est le
seul étage qui connaît une syntaxe de sortie, et chaque syntaxe reste dans son
émetteur : `render/dot.rs` pour le DOT, `render/drawio/xml.rs` pour le draw.io.
Ce que les deux partagent — classification sémantique des nœuds et des flux,
palettes — vit dans `render/mod.rs`. Sortie déterministe (tri stable) dans les
deux formats, pour des tests par comparaison de texte et des diffs git propres.

Le DOT délègue le placement à `dot`. Un fichier draw.io, lui, doit contenir les
positions : l'émetteur draw.io enchaîne donc trois sous-étapes — **scène**
(apparence, tailles, flux fusionnés), **placement** (positions et tracés,
calculés par la crate `elkrs`), **écriture** du XML.

---

## Le modèle de domaine

Le modèle de domaine est la représentation interne pivot, découplée de l'entrée
(HCL) comme de la sortie (DOT). Trois concepts :

### Nœuds

| Type | Origine | Identité |
|------|---------|----------|
| `Resource` | clé de `var.ressources` | la clé (ex. `devpimcore11docker`) |
| `Endpoint` | `*_cidr`, `*_prefix_list`, référence non résolue | identité canonique (voir dédup) |

Une `Resource` porte : sa clé, son `name`, son `type` (ec2, nlb, …).
Un `Endpoint` porte : son label (valeur résolue ou référence), et une
éventuelle **description** (le nom de la référence d'origine, ex.
`local.datasolution_cidr`).

### Arêtes

Une arête = **un flux** (`var.flows[*]`), orientée **source → destination**.

> **Invariant — une arête par flux.** Le code Terraform de glowwiththeflow
> génère pour un même flux interne-à-interne *deux* règles (ingress + egress).
> Ce sont deux faces d'un même flux logique : flowghetti dessine **une seule
> arête**, jamais deux.

Une arête porte un **label** dérivé du protocole et du/des port(s) :
`tcp/443`, `udp/53`, `tcp/10000-10100`, `all` (protocol `all`, port `0`).

### Déduplication des endpoints

Deux flux qui pointent vers la même cible externe convergent vers **le même
nœud**. La clé de dédup d'un endpoint est son **identité canonique** :
- référence non résolue → le chemin de la référence (`module.x.y`) ;
- valeur résolue → l'ensemble trié des CIDR / IDs de prefix-list.

### Zones (groupes visuels)

Un **groupe** (`Group`) est une zone qui rassemble visuellement un sous-ensemble
de nœuds. Le modèle porte une liste de groupes (`Graph.groups`) ; chaque nœud
référence au plus un groupe par son id (`Node.group`), les nœuds sans groupe
restant au niveau racine. Un groupe porte un `id` (base de l'id de cluster DOT),
un `label` lisible et un `kind` (`GroupKind`).

Zones livrées :
- **VPC** — les ressources internes d'une instance glowwiththeflow partagent son
  argument `vpc` (les security groups y sont déclarés) ; elles sont rassemblées
  dans une zone par VPC, label `VPC <id>`. Le `vpc` est résolu au mieux (littéral
  → `local`/`var`) ; quand la valeur est inconnaissable en statique (sortie de
  module adossée à un attribut de ressource, `data.*`, …), la zone est **quand
  même** créée et étiquetée par la **référence d'origine** (`VPC
  module.x.vpc_id`) — conforme à l'invariant « référence conservée ». Seul un
  `vpc` absent laisse les ressources hors-zone.
- **Named** — une zone **nommée par l'utilisateur** via
  [`local.flowghetti.groups`](#directives-utilisateur-localflowghetti). Elle
  extrait des endpoints externes précis (désignés par leur **référence
  d'origine**) hors d'`External` pour les rassembler sous un label métier
  (`Office`, `VPN`, …). Toutes les zones nommées partagent une même palette,
  distincte de VPC et d'External.
- **External** — le bucket **résiduel** : tout endpoint externe (CIDR,
  prefix-list, référence non résolue) qu'aucune zone nommée ne réclame y est
  rangé, pour matérialiser « le dehors » par opposition au VPC.

Une zone n'est matérialisée que si **au moins un nœud** y appartient (sortie
minimale). Ordre d'émission : VPC, puis les zones nommées (triées), puis External.
Le `kind` ne porte pas de couleur : c'est le `Theme` qui mappe une zone vers sa
palette de cluster (cf. décision de rendu).

---

## Directives utilisateur (`local.flowghetti`)

flowghetti lit un bloc **optionnel** `locals { flowghetti = { ... } }` dans le
dossier racine. C'est du Terraform valide et **inerte** (un local inutilisé qui
n'atteint jamais l'entrée réelle du module), que flowghetti interprète pour
façonner le graphe. Deux directives, lues en `resolve` (donnée brute) et
**appliquées en `build`** — le HCL ne fuit pas dans `build`, conformément au
découplage.

- **`merge`** — map `clé absorbée → clé canonique`. Fusionne plusieurs ressources
  en **un seul nœud** (cas d'une entité AWS découpée pour contourner la limite de
  règles par security group). C'est de la **déduplication de nœuds**, donc le
  rôle de `build`. Les chaînes `a → b → c` se résolvent transitivement ; les flux
  devenus self-loops après fusion sont droppés ; les flux parallèles devenus
  identiques sont absorbés par la dédup d'arêtes existante.
- **`groups`** — map `nom de zone → [références d'origine]`. Range les endpoints
  externes désignés (par leur **référence d'origine**, écrite telle quelle, p.ex.
  `"module.cidrs.office"`) dans une [zone nommée](#zones-groupes-visuels). Un
  endpoint n'appartient qu'à une zone (le premier nom de zone par ordre lexical
  gagne).

> **Invariant — best-effort.** Une cible de `merge` non déclarée (ou un cycle) est
> ignorée avec un warning, jamais une erreur ; la ressource garde son nœud. Une
> origine non listée reste dans `External`. Conforme à la résolution best-effort.

---

## Résolution des références

`resolve` tente de transformer chaque expression en valeur concrète, en
cascade. **Best-effort : aucune référence non résolue ne fait échouer le
programme** — on dégrade proprement en nœud symbolique.

1. **Littéral** — `["0.0.0.0/0"]`, `443`, `"tcp"` → utilisé tel quel.
2. **`local.<nom>`** — résolu depuis les blocs `locals {}` du dossier racine.
3. **`var.<nom>`** — résolu depuis les `*.tfvars` du dossier racine (précédence
   Terraform : `terraform.tfvars` < `*.auto.tfvars` en ordre lexical), sinon le
   `default` du bloc `variable {}`.
4. **`module.<nom>.<output>`** — résolu via le cache
   `.terraform/modules/modules.json` : on localise le dossier du module, on lit
   son `outputs.tf`, et on résout l'expression de l'output récursivement dans la
   **portée propre de ce module** (ses `locals` / `var`), avec garde anti-cycle.
   Les `var` du sous-module **passées en argument par l'appelant** sont
   propagées (résolues dans la portée de l'appelant) ; au-delà d'un niveau
   d'imbrication, la résolution dégrade en symbolique.
   `modules.json` est une entrée non fiable : un `Dir` n'est suivi que s'il est
   relatif et, canonicalisé, reste dans le dépôt englobant (premier ancêtre du
   dossier analysé, lui inclus, contenant `.git` — dossier ou fichier ; à
   défaut, le dossier analysé lui-même). Les modules locaux d'un dossier frère
   du même dépôt sont donc suivis ; chemins absolus, sorties du dépôt et
   symlinks sortants sont ignorés (dégradation en symbolique).
5. **Non résoluble** (`data.*`, module absent du cache, expression trop
   complexe) → **nœud symbolique** étiqueté par la référence.

Les scalaires d'un flux — `port`, `port_range` (l'objet et chacune de ses
bornes) et `protocol` — suivent les niveaux 1 à 3 (littéral, `local.*`, `var.*`)
dans la portée racine. Une valeur présente mais non résoluble n'est **jamais
remplacée par une valeur inventée** (`0`, `tcp`) : le port dégrade en « pas de
port » (une plage dont une borne manque est abandonnée en entier), le protocole
garde la référence telle qu'écrite (`var.proto/443`), et un warning sur stderr
nomme le flux et l'expression.

Lors de la résolution, un sous-ensemble de **fonctions HCL de composition de
listes** est évalué — `flatten`, `concat`, `distinct`, `compact`, `sort`,
`toset`, `tolist`, `setunion` — afin qu'un output construit par
`distinct(flatten([...]))` se résolve. Toute autre fonction reste non résolue
(dégradation symbolique).

> **Invariant — la référence d'origine est toujours conservée.** Même quand une
> valeur est résolue (niveaux 2–4), le nom de la référence
> (`local.something_cidr`, `module.cidrs.offices_and_vpn`) est gardé comme
> **description** du nœud. Label = valeur, description = origine.

---

## Invariants

Ces règles ne se négocient pas. Tout changement qui en viole un est rejeté.

1. **Analyse statique pure.** Jamais d'exécution de `terraform`/`tofu`, jamais
   d'appel réseau, jamais de credentials. On lit des fichiers : `*.tf` et le
   cache `.terraform/modules`.
2. **Modèle de domaine découplé.** Le HCL ne fuit pas dans `render`, le DOT ne
   fuit pas dans `parse`/`resolve`. L'étage `build` ne dépend ni de l'un ni de
   l'autre.
3. **Une arête par flux** (jamais ingress + egress dédoublés).
4. **Résolution best-effort.** Une référence non résolue dégrade en nœud
   symbolique ; elle ne provoque jamais d'erreur fatale.
5. **Déterminisme.** Même entrée → même sortie, octet pour octet, en DOT comme
   en draw.io (tri stable des nœuds et des arêtes ; pour le draw.io, version
   d'`elkrs` figée et coordonnées arrondies à une décimale). Indispensable pour tester par comparaison de texte
   et pour des diffs propres.
6. **Tout est testable.** Chaque étage a ses tests. Les fixtures de référence
   sont les `tests/` de glowwiththeflow plus des cas clients anonymisés.

---

## Structure du code (Rust)

Un crate avec une bibliothèque (`lib.rs`) et un binaire fin (`main.rs`). Chaque
module correspond à exactement un étage du pipeline ou au modèle pivot.

| Chemin | Rôle |
|--------|------|
| `src/main.rs` | Binaire : parsing des arguments, orchestration du pipeline |
| `src/cli.rs` | Définition de l'interface en ligne de commande |
| `src/parse/` | Étage 1 — chargement et parsing HCL (`hcl-rs`) |
| `src/resolve/` | Étage 2 — portée et résolution des références |
| `src/model.rs` | Le modèle de domaine (Resource, Endpoint, Flow, Graph) |
| `src/build/` | Étage 3 — construction du graphe de domaine |
| `src/render/mod.rs` | Étage 4 — choix du format, classification et palettes partagées |
| `src/render/dot.rs` | Émetteur DOT |
| `src/render/drawio/scene.rs` | draw.io : modèle → scène (apparence, tailles, fusion des flux) |
| `src/render/drawio/layout.rs` | draw.io : placement. **Seul fichier qui connaît `elkrs`** |
| `src/render/drawio/xml.rs` | draw.io : écriture du XML. Seul fichier qui connaît draw.io |

**Règle :** un fichier appartient à exactement un étage. En cas de doute, c'est
que la frontière entre deux étages est mal placée — on la corrige, on ne mélange
pas.

### Conventions

- **Commits atomiques** : un changement logique = un commit, indépendamment
  vérifiable. Message `type(scope): message` (`feat`, `fix`, `refactor`,
  `chore`, `docs`, `test` ; scope = `parse`, `resolve`, `build`, `render`,
  `cli`…).
- **Doc synchronisée** : tout changement structurel (nouvel étage, nouveau type
  de nœud, nouvelle option CLI) met à jour la doc dans le **même commit**.

---

## Ce qui n'a pas sa place dans flowghetti

| Idée | Pourquoi pas |
|------|--------------|
| Exécuter `terraform plan` / lire le state | Viole « analyse statique pure » |
| Appeler l'API AWS pour résoudre une valeur | Idem — flowghetti ne touche jamais le réseau |
| Rendre soi-même un PNG/SVG en intégrant graphviz | On émet du DOT ou du draw.io ; `dot` ou la CLI draw.io rend. Découplage entrée/sortie |
| Appeler `dot` ou draw.io pour placer les nœuds | Viole « analyse statique pure » et le déterminisme (le résultat dépendrait de leur version) |
| Parser du HCL dans l'étage `render` | Viole le découplage du modèle de domaine |
| Faire planter le programme sur une `data.*` non résolue | Viole « résolution best-effort » |
| Modifier les fichiers `.tf` | flowghetti lit, il n'écrit jamais dans la source |

---

## La porte CI

La recette `just ci` enchaîne les portes de qualité. Aucun commit ne doit
laisser le projet dans un état cassé.

| Porte | Commande |
|-------|----------|
| Format | `cargo fmt --check` |
| Lint | `cargo clippy --all-targets -- -D warnings` |
| Tests | `cargo test` |
| Build | `cargo build --release` |

L'environnement de développement est fourni par un **flake Nix** (`nix develop`)
embarquant la toolchain Rust, clippy, rustfmt, `just`, et `graphviz` (pour
valider que le DOT produit est rendable dans les tests). La CLI draw.io n'en
fait pas partie : les goldens `.drawio` se comparent en texte.

---

## Décisions de rendu

Choix actés pour l'étage `render` :

1. **Sortie : DOT sur stdout.** `flowghetti <dir> | dot -Tsvg > schema.svg`.
   Pas de dépendance runtime à graphviz, tests par comparaison de texte. Un flag
   `--render -o fichier.svg` (qui appellerait `dot`) pourra venir plus tard ;
   il n'est pas dans le périmètre initial.
2. **Orientation : flag `--rankdir`, défaut `LR`.** Gauche→droite par défaut,
   surchargeable (`TB`, etc.).
3. **Endpoints externes : nœud unique partagé (déduplication).** Toutes les
   arêtes vers/depuis une même cible externe (ex. `0.0.0.0/0`) convergent vers
   un seul nœud. Conforme à l'invariant de dédup ci-dessus.
4. **Label d'arête — propriété dérivée.** Le flux porte un `protocol` et un
   `port` **structurés** dans le modèle (`Edge`) ; le texte affiché — `tcp/443`,
   plage `tcp/10000-10100`, `all` pour protocol `all` — est dérivé via
   `Edge::label()` et émis par `render`, jamais pré-formaté en amont. `render`
   reste seul maître de la présentation et dispose de la donnée structurée pour
   styler l'arête (cf. coloration par protocole).
5. **Style des nœuds : forme sémantique + palette de thème.** La *forme* encode
   la catégorie de la ressource et ne dépend **pas** du thème : `lb`
   (nlb/alb/elb…) → ellipse, `db` (rds/aurora/dynamodb…) → cylindre, `serverless`
   (lambda) → component, `compute` (ec2/ecs/eks…) → box **arrondie**, type inconnu
   → box arrondie neutre. Les endpoints externes : CIDR / prefix-list → note,
   référence non résolue → note **en pointillés** (pour repérer les trous). La
   classification `type → catégorie` (sémantique, dans `classify`) est séparée de
   la **palette** (`Theme`), qui fournit le remplissage (dégradé vertical) et la
   **bordure colorée** de chaque catégorie. Le type reste inscrit dans le label
   (`dev-mdm\n(ec2)`).
6. **Style des arêtes : couleur par protocole/port.** L'arête est classée en
   catégorie sémantique (`classify_edge`, indépendant du thème) à partir de son
   protocole et de son port : web sécurisé (443/8443) → bleu **épais**, accès
   admin (22/3389) → orange, base de données (5432/3306/1433/…) → vert, règle
   permissive `all` → **rouge, gras et pointillé** (signalée fort), tout le reste
   → gris neutre. La couleur vient de la palette du `Theme` ; l'emphase
   (gras/pointillé/épaisseur) est structurelle. Toute combinaison protocole/port
   non reconnue **dégrade en neutre**, jamais d'erreur.
7. **Thème : flag `--theme`, défaut `light`.** Sélectionne la palette nommée
   (`light` | `dark`). Un thème n'est **qu'une table de couleurs** (remplissages,
   bordures, couleurs d'arêtes, plus un fond et une couleur de texte optionnels) :
   formes, arrondis, emphase et structure du DOT sont identiques d'un thème à
   l'autre. Le `light` n'émet ni `bgcolor` ni `fontcolor` de nœud (sortie
   identique à l'historique) ; le `dark` opte pour un fond sombre et un texte
   clair. `render` expose `ThemeChoice` (sans dépendance clap) ; `cli` mappe son
   `--theme`.
8. **Légende : flag `--legend`, off par défaut.** Émet un sous-graphe
   `cluster_legend` documentant les catégories de nœuds (une vignette
   représentative par catégorie, alignées par une chaîne d'arêtes invisibles).
   Les vignettes sont stylées via la **palette du thème actif** (légende cohérente
   en light comme en dark). Opt-in pour garder le DOT minimal par défaut.
9. **Titre : flag `--title <texte>`, off par défaut.** Émet un label de graphe
   ancré en haut (`labelloc=t`). Le texte vient d'un **argument** : le modèle de
   domaine n'a aucune notion de stack/région, c'est donc à l'appelant de le
   fournir. En dark, le titre reçoit la couleur de texte claire du thème.
10. **Zones : clusters par défaut, placement souple.** Chaque [zone](#zones-groupes-visuels)
    du modèle est émise en `subgraph cluster_<id>` enveloppant ses nœuds membres
    (style `rounded,filled`, fill/bordure/`fontcolor` du label fournis par la
    palette du `Theme` selon le `GroupKind`). Activé **par défaut** (pas de
    flag) : regrouper est l'intérêt premier de la sortie. **Clusters souples** :
    on laisse `dot` placer les zones — en `LR`, les externes dérivent
    naturellement d'un côté via le sens des flux, sans contrainte de rang qui
    rigidifierait le graphe dès qu'il y a de l'egress. Une zone vide n'est jamais
    émise. Zones livrées : **VPC** (ressources internes, label `VPC <id>`),
    **Named** (zones nommées par l'utilisateur, palette teal partagée) et
    **External** (CIDR / prefix-list / non résolu, bucket résiduel) — VPC et
    External s'opposent dans le graphe, les zones nommées s'intercalant entre.
11. **Format : flag `--format dot|drawio`, défaut `dot`.** Les deux exports
    coexistent ; le DOT est inchangé. Le draw.io sort sur stdout, déjà placé et
    tracé ; c'est la CLI draw.io (`drawio -x`) qui en fait une image.
    `render` expose `Format` (sans dépendance clap) ; `cli` mappe son `--format`.
12. **draw.io — placement.** Rangement en couches selon le sens des flux et
    tracé orthogonal contournant les boîtes, par l'algorithme ELK « layered »
    (crate `elkrs`, version figée). Les zones hors VPC sont **épinglées dans la
    première couche** : les entrées se lisent dans le sens du flux. Un **flux
    sortant** (de l'intérieur vers une zone épinglée) est présenté **inversé**
    au moteur de placement, puis son tracé est retourné à l'écriture : il suit
    le même chemin court qu'un flux entrant, pointe de flèche côté extérieur,
    au lieu de contourner tout le schéma (le moteur fait toujours sortir une
    flèche du côté aval et entrer du côté amont). Si le placement
    échoue, flowghetti s'arrête avec une erreur qui suggère `--format dot` : pas
    de placement de secours.
13. **draw.io — apparence.** Une ressource dont le type a une icône AWS connue
    est dessinée par cette icône, avec son seul nom dessous ; sinon une boîte
    de la forme de sa catégorie, type entre parenthèses. Le VPC est le cadre de
    groupe AWS. Icônes et cadre VPC gardent les couleurs AWS quel que soit le
    thème ; le reste suit la palette du `Theme`. Les zones sont de vrais
    conteneurs draw.io. Les labels sont du texte brut (`html=0`) : un nom venu
    du Terraform n'est jamais interprété comme du HTML.
14. **draw.io — fusion des flux parallèles.** Les flux de même source et même
    destination sont dessinés en **une flèche** portant une ligne de label par
    flux (triées). Couleur de la catégorie commune, neutre si elles diffèrent ;
    l'emphase la plus forte l'emporte. C'est une décision de présentation locale
    à l'émetteur : le modèle garde une arête par flux, et le DOT n'est pas
    concerné.
15. **draw.io — options.** `--rankdir` fixe le sens du flux (`LR`, `TB`, `RL`,
    `BT`, insensible à la casse ; valeur inconnue → gauche-droite, sans
    erreur). `--theme` applique la même table de couleurs (fond, zones hors VPC,
    flèches, texte). `--title` ajoute une cellule de texte au-dessus du schéma.
    `--legend` n'a pas d'équivalent draw.io : `main` écrit un avertissement sur
    stderr et la sortie est produite sans légende.

---

**Dernière mise à jour :** 2026-12-05
**Statut :** Validé — prêt pour la rédaction de PROCEDURE_PLANS.md
