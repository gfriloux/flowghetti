# Plan v0.4.0 — second export : draw.io

**Type :** nouvelle option CLI + nouvel émetteur de rendu
**Branche :** `feat/v0.4.0`
**Statut :** Exécuté le 2026-12-05 — validé visuellement par l'utilisateur

> Rédigé selon `PROCEDURE_PLANS.md`. Ce plan modifie le texte de `DESIGN.md`
> (voir § Validation DESIGN) : c'est voulu et listé explicitement.

---

## Objectif

À partir du même code Terraform, flowghetti sait sortir **au choix** :

```sh
flowghetti <dir>                  > flux.dot      # inchangé, reste le défaut
flowghetti <dir> --format drawio  > flux.drawio   # nouveau
drawio -x -f png -o flux.png flux.drawio          # rendu par la CLI draw.io
```

Le fichier `.drawio` contient des boîtes déjà placées, des flèches à angle droit
déjà tracées, et les icônes AWS officielles. Il s'ouvre aussi dans draw.io pour
être retouché à la main.

## Pourquoi

Sur un graphe dense, `dot` produit des courbes qui partent dans tous les sens :
le schéma devient illisible. Un essai jetable sur un cas à 15 ressources et
50 flux a montré qu'un placement en colonnes avec tracé orthogonal règle le
problème (flèches séparées, aucune ne traverse une boîte, labels posés à côté de
leur flèche). On **ajoute** cet export sans toucher à l'existant : pas de bascule.

## Buts

- `--format dot|drawio`, défaut `dot`.
- Sortie draw.io lisible sur un graphe dense, sans retouche manuelle.
- Icônes AWS par type de ressource ; VPC dessiné comme le cadre de groupe AWS.
- Sortie draw.io **déterministe octet pour octet**, testée en golden comme le DOT.

## Hors périmètre

- Produire un PNG/SVG : c'est la CLI draw.io qui rend, comme `dot` pour le DOT.
- Écrire notre propre algorithme de placement ou de tracé.
- Fusionner les flux parallèles dans la sortie DOT (question séparée).
- `--legend` en draw.io (voir Décisions).

## Ce qui serait un échec

- Un seul golden `.dot` existant qui change.
- Une dépendance à Graphviz, à draw.io ou au réseau à l'exécution.
- Une sortie draw.io qui varie d'une exécution ou d'une machine à l'autre.

---

## Approches

La CLI draw.io ne place rien : elle rend un fichier déjà positionné. Toute la
question est donc « d'où viennent les positions et les tracés ».

| Approche | Résultat de l'essai | Verdict |
|---|---|---|
| `splines=ortho` dans le DOT | Flèches droites mais labels détachés de leur flèche | Rejeté |
| draw.io + positions calculées par `dot` | Lisible, mais flèches qui traversent des boîtes ; Graphviz requis à l'exécution ; positions variables selon sa version | Rejeté (viole analyse pure + déterminisme) |
| Placement écrit à la main en Rust | Non essayé ; 2 à 3 jours pour un résultat inférieur | Rejeté |
| **Crate ELK « layered » (`elkrs`)** | Le meilleur rendu des essais ; 15 ms ; deux exécutions identiques | **Retenu** |

`elkrs` (Apache-2.0) est un portage en Rust pur de l'algorithme ELK layered :
colonnes selon le sens des flux, zones imbriquées, tracé orthogonal avec
contournement des boîtes, place réservée pour les labels. `elk-layout`
(EPL-2.0, plus activement publié) donne un résultat équivalent et sert de
**solution de repli** si `elkrs` n'est plus maintenue.

---

## Décisions

### Prises avec l'utilisateur

1. Deux exports coexistent ; DOT reste le défaut et ne change pas.
2. Placement et tracé par `elkrs`.
3. Les zones externes (Office, VPN, External, …) sont épinglées dans la
   **première colonne** : les entrées se lisent de gauche à droite. Les flux
   sortants reviennent donc vers la gauche en contournant le VPC ; accepté.
4. flowghetti passe sous licence **Apache-2.0**.

### Prises par le rédacteur (à corriger si besoin)

5. **Emplacement du code.** `src/render/` devient :
   - `mod.rs` — `Format`, `ThemeChoice`, classification partagée (`classify`,
     `classify_edge`) et palettes ;
   - `dot.rs` — l'émetteur actuel, déplacé sans changement de comportement ;
   - `drawio/layout.rs` — modèle → graphe ELK → positions et tracés. **Seul
     fichier qui connaît `elkrs`** (remplacer la crate ne touche que lui) ;
   - `drawio/xml.rs` — positions + modèle → XML draw.io. Seul fichier qui
     connaît la syntaxe draw.io.
6. **Version d'`elkrs` figée exactement** (`=0.1.1`). Un changement de version
   peut déplacer des boîtes ; on ne monte de version que volontairement, en
   régénérant les goldens `.drawio`.
7. **Coordonnées arrondies** à une décimale à l'écriture, pour des goldens
   stables et des diffs lisibles.
8. **Fusion des flux parallèles** (même source, même destination) en **une
   flèche** portant un label multi-ligne (`tcp/9200` / `tcp/9300`, triés). C'est
   une décision de présentation locale à l'émetteur draw.io : le modèle garde
   une arête par flux. Couleur : celle de la catégorie si tous les flux la
   partagent, neutre sinon ; l'emphase la plus forte l'emporte (gras, pointillé).
9. **Icônes.** Table `type → icône AWS` dans `drawio/xml.rs`, à côté de la
   classification existante. Type sans icône connue → boîte arrondie avec le
   type entre parenthèses, comme en DOT. Avec icône, le label n'affiche que le
   nom. Endpoints externes : forme « note » ; référence non résolue : note en
   pointillés.
10. **Zones = vrais conteneurs draw.io** : déplacer le VPC à la main déplace
    ses ressources.
11. **Taille des textes.** ELK a besoin de la largeur des labels ; on l'estime
    par le nombre de caractères (pas de mesure de police : déterministe).
12. **Options existantes en draw.io :**
    - `--rankdir` → direction ELK (`LR`→droite, `TB`→bas, `RL`→gauche, `BT`→haut) ;
    - `--theme` → même table de couleurs (zones, flèches, fond) ; les icônes
      AWS gardent leurs couleurs officielles ;
    - `--title` → une cellule de texte au-dessus du schéma ;
    - `--legend` → **non supporté en v0.4.0** : avertissement sur stderr,
      sortie produite sans légende (esprit best-effort).
13. **Tests.** Un golden `tests/golden/<cas>.drawio` par fixture existante, plus
    une nouvelle fixture `dense` (le cas de l'essai) avec ses deux goldens. Les
    tests comparent du texte : draw.io n'est **pas** requis pour `just ci`.
14. **Nix.** `nix/package.nix` suit `Cargo.lock` (rien à faire) ; vérifier que
    `just build-static` (musl) compile encore avec `elkrs`.
15. **Licence.** Champ `license = "Apache-2.0"` dans `Cargo.toml` + fichier
    `LICENSE`, dans un commit `chore` séparé en tête de plan.

16. **Cadre du VPC.** Comme les icônes, il garde l'aspect AWS officiel (bordure
    violette, pictogramme en coin, pas de remplissage) quel que soit le thème.
    Les autres zones (nommées, External) suivent la palette du thème.
17. **Échec du placement.** Si `elkrs` renvoie une erreur, flowghetti s'arrête
    avec un message clair qui suggère `--format dot`. Pas de placement de
    secours : ce serait un second chemin de code à maintenir. (Le best-effort
    de `DESIGN.md` porte sur la résolution des références, pas sur le rendu.)
18. **Portée du déterminisme.** Les goldens `.drawio` doivent être identiques
    entre le binaire normal (glibc) et le binaire statique (musl), sur x86_64 :
    ce sont les deux cibles du projet. À vérifier **tôt** sur la fixture
    `dense`, avant d'écrire l'émetteur complet ; un écart remettrait en cause
    la décision 7 ou le choix de la crate.
19. **Validation visuelle.** Les goldens prouvent la stabilité, pas la
    lisibilité. Avant livraison : rendre `dense` et `dalim_cluster` avec la CLI
    draw.io, déposer les PNG dans `demo/v0.4.0/` (comme pour v0.2.0 et v0.3.0)
    et les faire valider par l'utilisateur face au rendu cible. Étape manuelle,
    hors `just ci`.

---

## Validation DESIGN

| Invariant | Statut |
|---|---|
| 1. Analyse statique pure | Respecté : `elkrs` est une bibliothèque, aucun processus externe |
| 2. Modèle découplé | Respecté : ni ELK ni le XML ne sortent de `render/drawio/` |
| 3. Une arête par flux | Respecté dans le modèle ; la fusion visuelle est propre à l'émetteur (décision 8) |
| 4. Best-effort | Respecté : type inconnu → boîte neutre ; `--legend` → avertissement |
| 5. Déterminisme | Étendu au `.drawio` (décisions 6, 7, 11) |
| 6. Tout est testable | Goldens `.drawio` |

**Textes de `DESIGN.md` à mettre à jour** (dans le commit qui introduit le
changement correspondant) :

- « Ce qu'est flowghetti » : produit un graphe DOT **ou draw.io**.
- Étage 4 `render` : deux émetteurs ; le placement n'existe que côté draw.io.
- Table « Structure du code » : nouveaux fichiers.
- « Décisions de rendu » : nouvelle entrée pour `--format` et les règles 3, 8, 9, 12.
- La ligne « Rendre soi-même un PNG/SVG » reste vraie et est conservée.

---

## Laissé à l'implémenteur

- La table complète `type → icône AWS` pour tous les types connus de `classify`.
- Les valeurs d'espacement ELK (point de départ : celles de l'essai).
- Label de flèche : attaché à sa flèche (il la suit quand on la déplace) si le
  calcul de position le permet simplement ; sinon cellule de texte séparée.
- Le découpage interne de `layout.rs` / `xml.rs`.

## Références de l'essai

Conservées dans `demo/v0.4.0-essai/` (code jetable, à ne pas intégrer tel quel) :

- `dense/main.tf` — **c'est la fixture `dense`** à copier sous `tests/fixtures/` ;
- `I_elkrs_entree_gauche.png` — **le rendu cible** ; `A_dot_actuel.png` — le
  rendu `dot` du même cas, pour comparaison ;
- `dot2elk.py` + `elk_in_first.json` — le graphe ELK et les options utilisées ;
- `elk2drawio.py` — les styles draw.io et les noms d'icônes AWS ;
- `elktest_main.rs` — l'appel à `elkrs`.

Deux pièges relevés :

- `elkrs` ne recopie pas les champs inconnus du JSON d'entrée : garder nos
  attributs (couleur, type, …) dans une table à part, indexée par identifiant.
- Les coordonnées d'une flèche sont relatives au nœud qui la porte dans la
  sortie, pas à la racine.

---

# Étapes atomiques

> **Pour un agent exécutant :** sous-procédure requise —
> `superpowers:subagent-driven-development` (recommandé) ou
> `superpowers:executing-plans`. Exécuter étape par étape ; les cases `- [ ]`
> servent au suivi. La conception ci-dessus fait partie du plan : la lire avant.

**But :** `flowghetti <dir> --format drawio` écrit un fichier draw.io placé et
tracé, sans changer un octet de la sortie DOT.

**Architecture :** `render` gagne un second émetteur. Le modèle de domaine est
traduit en une *scène* (tailles, icônes, flèches fusionnées), placée par
`elkrs`, puis sérialisée en XML. Chaque sous-module ne connaît qu'une chose.

**Pile :** Rust 2024, `elkrs =0.1.1`, `serde_json` (déjà présent). Tests golden.

## Contraintes globales

- Aucun fichier `tests/golden/*.dot` existant ne change, à aucune étape.
- `elkrs` figée : `elkrs = "=0.1.1"`.
- Aucun appel à un processus externe ni au réseau dans le code livré.
- Coordonnées écrites avec une décimale (`{:.1}`) ; ne jamais écrire `-0.0`.
- Toute itération qui influence la sortie suit un ordre défini (pas de `HashMap`).
- Identifiants ELK et draw.io **générés** (`z0`, `n0`, `e0`, … par indice) : les
  identifiants du modèle (`cidr:0.0.0.0/0`) ne sortent jamais dans le XML comme id.
- Chaque étape se termine par `just ci` vert, puis un commit `type(scope): message`.
- Doc (`DESIGN.md`, `README.md`) mise à jour **dans le commit** qui introduit le
  changement structurel.

## Points de vigilance (non couverts par la conception, testés ci-dessous)

1. **Texte à échapper** : un nom, un titre ou un label contenant `&`, `<`, `>`
   ou `"` doit donner un XML valide → test à l'étape 6.
2. **Label multi-ligne** : un endpoint à plusieurs CIDR a un label sur plusieurs
   lignes ; sa boîte doit être dimensionnée sur la ligne la plus longue et le
   nombre de lignes → test à l'étape 4.
3. **Flux en sens inverse** : `a → b` et `b → a` restent **deux** flèches ; seuls
   les flux de même source **et** même destination fusionnent → test à l'étape 4.
4. **Graphe sans flèche, ou nœud hors zone** (ressource sans `vpc`) : sortie
   valide, pas d'erreur → tests aux étapes 5 et 6.
5. **`--rankdir` inconnu** : le DOT le transmet tel quel ; en draw.io une valeur
   inconnue retombe sur gauche→droite, sans erreur → test à l'étape 7.

## Carte des fichiers

| Fichier | Rôle | Étape |
|---|---|---|
| `LICENSE`, `Cargo.toml` | Licence Apache-2.0 | 1 |
| `src/render/mod.rs` | `Format`, `ThemeChoice`, `render()`, classification et palettes partagées | 2, 6 |
| `src/render/dot.rs` | Émetteur DOT (code actuel déplacé) | 2 |
| `src/render/drawio/mod.rs` | `to_drawio()` : enchaîne scène → placement → XML | 6 |
| `src/render/drawio/scene.rs` | Modèle → scène : apparence, tailles, fusion des flux | 4 |
| `src/render/drawio/layout.rs` | Scène → positions. Seul fichier qui connaît `elkrs` | 5 |
| `src/render/drawio/xml.rs` | Scène + positions → XML. Seul fichier qui connaît draw.io | 6 |
| `src/error.rs`, `src/lib.rs`, `src/cli.rs`, `src/main.rs` | `Error::Layout`, `run(format)`, `--format` | 6, 7 |
| `tests/golden.rs`, `tests/golden/*.drawio` | Goldens draw.io | 6, 7 |
| `tests/fixtures/dense/`, `tests/fixtures/icones/` | Nouvelles fixtures | 3, 6 |
| `DESIGN.md`, `README.md`, `demo/v0.4.0/` | Doc et démo | 6, 7, 8 |

---

### Étape 1 — Licence Apache-2.0

**Fichiers :** créer `LICENSE` (texte officiel Apache-2.0) ; modifier
`Cargo.toml` (`license = "Apache-2.0"`), `README.md` (section Licence).

- [ ] Ajouter les trois éléments.
- [ ] Vérification : `just ci` vert ; `cargo metadata --no-deps --format-version 1 | grep -o '"license":"[^"]*"'` affiche `"license":"Apache-2.0"`.
- [ ] Commit : `chore: license under Apache-2.0`

### Étape 2 — Scinder `render` (refactor pur)

**Fichiers :** créer `src/render/dot.rs` ; modifier `src/render/mod.rs`.

**Produit :**
- `render::dot::to_dot(graph, rankdir, choice, legend, title) -> String` (signature inchangée) ; `render::to_dot` reste accessible par ré-export.
- Restent dans `mod.rs`, visibles de `render::*` (`pub(super)`) : `ThemeChoice`, `Theme` (+ `light()`/`dark()`), `Paint`, `ZonePaint`, `ResourceCategory`, `classify`, `EdgeCategory`, `classify_edge`.
- Nouvelle fonction partagée `pub(super) fn emphasis(category: &EdgeCategory) -> Emphasis` avec `struct Emphasis { bold: bool, dashed: bool, thick: bool }`, extraite du code qui fixe aujourd'hui gras/pointillé/épaisseur ; l'émetteur DOT l'utilise.

- [ ] Déplacer le code, sans changement de comportement. Les tests unitaires suivent leur code.
- [ ] Vérification : `just ci` vert et `git status --short tests/golden` vide.
- [ ] Commit : `refactor(render): split DOT emitter from shared classification`

### Étape 3 — Fixture `dense`

**Fichiers :** créer `tests/fixtures/dense/main.tf` (copie de
`demo/v0.4.0-essai/dense/main.tf`), `tests/golden/dense.dot`.

- [ ] Copier la fixture, lancer `just bless`.
- [ ] Vérification : `git status --short tests/golden` ne liste **que** `dense.dot` ; `grep -c -- '->' tests/golden/dense.dot` affiche `50`.
- [ ] Commit : `test(render): add dense fixture`

### Étape 4 — La scène (`scene.rs`)

**Fichiers :** créer `src/render/drawio/scene.rs` et un `src/render/drawio/mod.rs`
minimal qui le déclare ; déclarer `mod drawio;` dans `src/render/mod.rs`.

**Produit :**

```rust
pub(super) struct Size { pub w: f64, pub h: f64 }
pub(super) struct Scene { pub zones: Vec<Zone>, pub cells: Vec<Cell>, pub arrows: Vec<Arrow> }
pub(super) struct Zone { pub label: String, pub kind: GroupKind, pub label_size: Size }
pub(super) struct Cell {
    pub label: String,            // nom seul si icône, sinon label du modèle
    pub look: Look,
    pub size: Size,
    pub label_below: Option<Size>, // Some = label dessiné sous une icône
    pub zone: Option<usize>,       // indice dans Scene.zones
    pub tooltip: Option<String>,
}
pub(super) enum Look {
    Icon(&'static str),            // fragment de style draw.io de l'icône AWS
    Box(ResourceCategory),         // ressource sans icône connue
    Cidr, PrefixList, Unresolved,
}
pub(super) struct Arrow {
    pub from: usize, pub to: usize, // indices dans Scene.cells
    pub labels: Vec<String>,        // un par flux fusionné, triés
    pub category: EdgeCategory,     // Neutral si les flux diffèrent
    pub emphasis: Emphasis,         // OU logique des emphases des flux
    pub label_size: Size,
}
pub(super) fn build(graph: &Graph) -> Scene
```

**Valeurs fixées** (issues de l'essai) : icône 48×48 ; label sous icône
6,5 px/caractère × 14 ; boîte sans icône `7,5 × (ligne la plus longue) + 24` de
large, `22 + 14 × (nombre de lignes)` de haut ; label de flèche
`6 × (ligne la plus longue) + 4` × `13 × (nombre de lignes)` ; label de zone
`7 × longueur + 30` × 16.

**Ordre :** `zones` suit `graph.groups`, `cells` suit `graph.nodes`, `arrows`
est trié par `(from, to)`.

**Table des icônes** (point de départ, à compléter pour tous les types de
`classify` ; un type absent → `Look::Box`). Nom = forme `mxgraph.aws4.<nom>` :
`ec2|instance|vm`→`ec2`, `ecs|container`→`ecs`, `fargate`→`fargate`,
`eks|node`→`eks`, `lambda|function`→`lambda` (orange `#ED7100`) ;
`rds|db|database|postgres|postgresql|mysql|mariadb`→`rds`, `aurora`→`aurora`,
`dynamodb`→`dynamodb`, `elasticache|redis|memcached`→`elasticache` (magenta
`#C925D1`) ; `alb`→`application_load_balancer`, `nlb`→`network_load_balancer`,
`elb|clb`→`classic_load_balancer`, `gwlb`→`gateway_load_balancer`,
`lb|loadbalancer`→`elastic_load_balancing` (violet `#8C4FFF`). Styles complets :
voir `ICONS`, `res()` et `plain()` dans `demo/v0.4.0-essai/elk2drawio.py`.

- [ ] Écrire les tests (ils échouent) :
  - `merges_parallel_flows` : `a→b tcp/9300` + `a→b tcp/9200` ⇒ 1 flèche, `labels == ["tcp/9200", "tcp/9300"]`.
  - `keeps_opposite_flows_apart` : `a→b` + `b→a` ⇒ 2 flèches.
  - `mixed_categories_fall_back_to_neutral` : `a→b tcp/443` + `a→b tcp/8080` ⇒ catégorie `Neutral`, `emphasis.thick == true`.
  - `permissive_emphasis_survives_merge` : `a→b all` + `a→b tcp/22` ⇒ `emphasis.dashed && emphasis.bold`.
  - `icon_for_known_type` : type `ec2` ⇒ `Look::Icon`, `size == 48×48`, `label == "web-1"` (sans `(ec2)`).
  - `box_for_unknown_type` : type `mainframe` ⇒ `Look::Box`, label contenant `(mainframe)`.
  - `multiline_label_sizes_the_box` : label `"1.1.1.1/32\n2.2.2.2/32"` ⇒ `w == 7.5*10+24`, `h == 22+14*2`.
  - `ungrouped_node_has_no_zone` : nœud avec `group: None` ⇒ `zone == None`.
- [ ] Implémenter `build`.
- [ ] Vérification : `cargo test scene::` vert, puis `just ci`.
- [ ] Commit : `feat(render): build the draw.io scene from the domain graph`

### Étape 5 — Le placement (`layout.rs`)

**Fichiers :** créer `src/render/drawio/layout.rs` ; modifier `Cargo.toml`
(`elkrs = "=0.1.1"`), `Cargo.lock`.

**Consomme :** `Scene` (étape 4). **Produit :**

```rust
pub(super) enum Direction { Right, Down, Left, Up }
pub(super) struct Point { pub x: f64, pub y: f64 }
pub(super) struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }
pub(super) struct Route { pub points: Vec<Point>, pub label: Rect } // absolu ; points = départ, coudes, arrivée
pub(super) struct Placement {
    pub width: f64, pub height: f64,
    pub zones: Vec<Rect>,   // absolu, même ordre que Scene.zones
    pub cells: Vec<Rect>,   // RELATIF à la zone si Cell.zone est Some, absolu sinon
    pub arrows: Vec<Route>, // même ordre que Scene.arrows
}
pub(super) fn place(scene: &Scene, direction: Direction) -> Result<Placement, String>
```

**Graphe ELK à construire** (référence : `demo/v0.4.0-essai/dot2elk.py` et
`elk_in_first.json`). Options racine : `elk.algorithm=layered`,
`elk.direction=<RIGHT|DOWN|LEFT|UP>`, `elk.hierarchyHandling=INCLUDE_CHILDREN`,
`elk.edgeRouting=ORTHOGONAL`, `elk.layered.spacing.nodeNodeBetweenLayers=70`,
`elk.spacing.nodeNode=40`, `elk.spacing.edgeEdge=12`, `elk.spacing.edgeNode=18`,
`elk.layered.spacing.edgeEdgeBetweenLayers=12`,
`elk.layered.spacing.edgeNodeBetweenLayers=18`, `elk.edgeLabels.inline=false`,
`elk.spacing.edgeLabel=3`. Zone : `elk.padding=[top=34,left=24,bottom=24,right=24]`,
label `INSIDE V_TOP H_LEFT` ; **toute zone dont `kind != Vpc`** reçoit
`elk.layered.layering.layerConstraint=FIRST`. Cellule à icône : label
`OUTSIDE V_BOTTOM H_CENTER`. Toutes les flèches sont déclarées à la racine.

**Pièges :** les coordonnées d'une flèche en sortie sont relatives au nœud qui la
porte (racine ou zone) : les ramener en absolu. `elkrs` ne recopie pas les
champs inconnus : retrouver cellules et flèches par leur identifiant généré.
Appel : `elkrs::create_elk().layout_json(&str)` (voir `elktest_main.rs`).

- [ ] Écrire les tests (ils échouent) :
  - `target_sits_right_of_source` : 2 cellules, 1 flèche, `Right` ⇒ `cells[1].x > cells[0].x`.
  - `down_direction_stacks_vertically` : idem en `Down` ⇒ `cells[1].y > cells[0].y`.
  - `external_zone_is_pinned_first` : zone External (cible d'un flux sortant) + zone VPC ⇒ `zones[external].x < zones[vpc].x`.
  - `route_is_orthogonal` : pour chaque paire de points consécutifs d'une route, `x` égaux ou `y` égaux.
  - `placement_is_deterministic` : deux appels sur la même scène ⇒ résultats égaux.
  - `no_arrows_still_places` : 2 cellules, 0 flèche ⇒ `Ok`, 2 rectangles.
- [ ] Implémenter `place`.
- [ ] Vérification : `cargo test layout::` vert, `just ci`, puis `just build-static` réussit (compilation musl avec `elkrs`).
- [ ] Commit : `feat(render): place the draw.io scene with elkrs`

### Étape 6 — XML, `--format drawio`, goldens

**Fichiers :** créer `src/render/drawio/xml.rs`, `tests/fixtures/icones/main.tf`
(une ressource par type de la table des icônes + un type inconnu, reliées en
chaîne), `tests/golden/*.drawio` ; modifier `src/render/drawio/mod.rs`,
`src/render/mod.rs`, `src/error.rs`, `src/lib.rs`, `src/cli.rs`, `src/main.rs`,
`tests/golden.rs`, `DESIGN.md`, `README.md`.

**Produit :**

```rust
// render/mod.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Format { #[default] Dot, Drawio }
pub fn render(graph: &Graph, format: Format, rankdir: &str, theme: ThemeChoice,
              legend: bool, title: Option<&str>) -> crate::Result<String>
// render/drawio/mod.rs
pub fn to_drawio(graph: &Graph, rankdir: &str, theme: ThemeChoice,
                 title: Option<&str>) -> crate::Result<String>
// render/drawio/xml.rs
pub(super) fn write(scene: &Scene, placement: &Placement, theme: &Theme,
                    title: Option<&str>) -> String
// error.rs
#[error("draw.io layout failed: {0} (try --format dot)")] Layout(String)
// lib.rs — `format` devient le 2e paramètre
pub fn run(dir: &Path, format: Format, rankdir: &str, theme: ThemeChoice,
           legend: bool, title: Option<&str>) -> Result<String>
// cli.rs
#[arg(long, value_enum, default_value = "dot")] pub format: Format  // Dot | Drawio
```

**Règles d'écriture XML** (styles de référence : `elk2drawio.py`) :
- Squelette : `<mxfile><diagram name="flows"><mxGraphModel grid="0" page="0"><root>` + cellules `0` et `1`.
- Ordre d'émission : zones, cellules, flèches, labels de flèche ; ids `z<i>`, `n<i>`, `e<i>`.
- Une cellule dans une zone a `parent="z<i>"` et des coordonnées relatives (vrai conteneur).
- Zone VPC : style groupe AWS, bordure `#8C4FFF`, `fillColor=none`, quel que soit le thème. Autres zones : `ZonePaint` du thème.
- Flèche : attachée (`source`/`target`), sans `edgeStyle`, coudes en `<Array as="points">`, points d'attache `exitX/exitY/entryX/entryY` calculés depuis le premier et le dernier point de la route, bornés à `[0, 1]`. Couleur du thème selon `category` ; `thick` → épaisseur 2.2 sinon 1.4 ; `bold` → 2.2 ; `dashed` → `dashed=1`.
- Label de flèche : lignes jointes par `<br>`, couleur de la flèche.
- `tooltip` d'une cellule → attribut `tooltip` via un `<UserObject>` ou équivalent draw.io.
- Tout texte passe par une fonction d'échappement XML unique.
- `--rankdir` dans cette étape : `LR` seulement est garanti (les autres valeurs arrivent à l'étape 7).

- [ ] Écrire les tests (ils échouent) :
  - `xml::escapes_markup` : nom `a & <b> "c"` ⇒ la sortie contient `a &amp; &lt;b&gt; &quot;c&quot;` et aucun `&` nu.
  - `xml::model_ids_do_not_leak` : nœud d'id `cidr:0.0.0.0/0` ⇒ aucun `id="cidr:` dans la sortie.
  - `xml::empty_graph_is_valid` : graphe vide ⇒ sortie commençant par `<mxfile>` et finissant par `</mxfile>\n`.
  - `xml::never_writes_negative_zero` : la sortie d'un placement contenant `-0.0` ne contient pas `"-0.0"`.
  - `tests/golden.rs::golden_fixtures_drawio` : même boucle que `golden_fixtures`, avec `Format::Drawio` et `tests/golden/<nom>.drawio` ; `BLESS` régénère.
  - Adapter les appels existants de `flowghetti::run` dans `tests/golden.rs` (ajout de `Format::Dot`).
- [ ] Implémenter `write`, `to_drawio`, `render`, `Error::Layout`, `run`, `--format`.
- [ ] `just bless`, puis **relire** `tests/golden/dense.drawio` et `icones.drawio`.
- [ ] Vérification :
  - `just ci` vert ; `git diff --stat -- 'tests/golden/*.dot'` est vide (aucun `.dot` existant modifié ; seul `icones.dot` est nouveau).
  - `cargo run -- --help` montre `--format`.
  - **Déterminisme glibc/musl (décision 18)** — `git add -A` d'abord (le flake ne voit que les fichiers suivis), puis :
    `just build-static && for f in dense dalim_cluster icones; do ./result/bin/flowghetti tests/fixtures/$f --format drawio | cmp - tests/golden/$f.drawio || echo "ECART $f"; done`
    Attendu : aucune ligne `ECART`. **En cas d'écart : s'arrêter et remonter à l'utilisateur** (remet en cause la décision 7 ou la crate).
- [ ] Mettre à jour `DESIGN.md` (points listés en § Validation DESIGN, sauf options) et `README.md` (usage `--format drawio` + commande `drawio -x`).
- [ ] Commit : `feat(render): add draw.io export behind --format`

### Étape 7 — Options en draw.io

**Fichiers :** modifier `src/render/drawio/mod.rs`, `src/render/drawio/xml.rs`,
`src/main.rs`, `tests/golden.rs`, `DESIGN.md`, `README.md` ; créer
`tests/golden/dalim_cluster.dark.drawio`, `tests/golden/basique.title.drawio`,
`tests/golden/basique.tb.drawio`.

**Comportements :**
- `--rankdir` : `LR`→`Right`, `TB`→`Down`, `RL`→`Left`, `BT`→`Up`, insensible à la casse ; toute autre valeur → `Right`.
- `--theme dark` : fond via l'attribut `background` de `mxGraphModel` (`Theme.bg`), texte des cellules via `Theme.node_font`, zones non-VPC et flèches via la palette sombre. Icônes et cadre VPC inchangés.
- `--title` : cellule de texte `id="title"`, `x=0`, `y=-44`, largeur = `placement.width`, hauteur 32, taille 16, gras, centrée.
- `--legend` avec `--format drawio` : `main.rs` écrit sur stderr `flowghetti: --legend is not supported with --format drawio; ignored`, et la sortie est produite normalement, code de retour 0.

- [ ] Écrire les tests (ils échouent) :
  - `drawio::unknown_rankdir_falls_back_to_right` : `to_drawio(.., "ZZ", ..)` égale `to_drawio(.., "LR", ..)`.
  - `drawio::rankdir_is_case_insensitive` : `"tb"` égale `"TB"`.
  - `drawio::title_is_escaped` : titre `staging & prod` ⇒ sortie contenant `staging &amp; prod`.
  - Goldens : `dalim_cluster.dark.drawio`, `basique.title.drawio` (titre `staging / eu-west-1`), `basique.tb.drawio` (`TB`).
  - `drawio::legend_does_not_change_output` : `render(.., Format::Drawio, .., legend = true, ..)` égale la même avec `legend = false`.
- [ ] Implémenter.
- [ ] Vérification : `just ci` vert ; `cargo run -- tests/fixtures/basique --format drawio --legend >/dev/null` affiche l'avertissement et sort avec 0.
- [ ] Compléter `DESIGN.md` (entrée « Décisions de rendu » pour les options) et `README.md`.
- [ ] Commit : `feat(render): support rankdir, theme and title in draw.io export`

### Étape 8 — Démo et validation visuelle (manuelle)

**Fichiers :** créer `demo/v0.4.0/` (`dense.dot.png`, `dense.drawio`,
`dense.drawio.png`, `dalim_cluster.drawio.png`, `dalim.dark.drawio.png`,
`icones.drawio.png`).

- [ ] Générer les rendus (draw.io et graphviz viennent de `nix shell`, pas du projet) :
  `NIXPKGS_ALLOW_UNFREE=1 nix shell --impure nixpkgs#drawio nixpkgs#xvfb-run nixpkgs#graphviz -c bash -c '<commandes>'`
  avec, par cas : `xvfb-run -a drawio -x -f png -b 10 -o <sortie>.png <entrée>.drawio --no-sandbox`.
- [ ] Contrôles à faire soi-même avant de solliciter l'utilisateur :
  - `icones.drawio.png` : **aucune icône vide** (un nom `mxgraph.aws4.*` erroné rend un carré blanc) ; corriger la table et re-bénir si besoin.
  - `dalim.dark.drawio.png` : le fond sombre est bien rendu par la CLI.
  - `dense.drawio.png` : aucune flèche ne traverse une icône ; zones externes à gauche ; comparable à `demo/v0.4.0-essai/I_elkrs_entree_gauche.png`.
- [ ] **Faire valider les images par l'utilisateur** (décision 19).
- [ ] Après validation : supprimer `demo/v0.4.0-essai/`, passer `Cargo.toml` en `0.4.0`, `just ci`.
- [ ] Commit : `chore: release v0.4.0 with draw.io demo`
