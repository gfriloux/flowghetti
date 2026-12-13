# PROCEDURE_PLANS.md — Procédures de maintenance de flowghetti

> Ce document définit le processus standard pour planifier et exécuter les
> changements sur flowghetti. Chaque changement est décomposé en étapes
> atomiques, testables, indépendamment commitables et vérifiables.
>
> Lis [`DESIGN.md`](DESIGN.md) avant tout changement : si une idée ne s'inscrit
> pas dans les invariants, la réponse est non.

---

## Table des matières

- [Démarrage rapide](#démarrage-rapide)
- [Vue d'ensemble du processus](#vue-densemble-du-processus)
- [Types de changement & procédures](#types-de-changement--procédures)
  - [Ajouter un cas de flux ou d'endpoint](#ajouter-un-cas-de-flux-ou-dendpoint)
  - [Ajouter un niveau de résolution](#ajouter-un-niveau-de-résolution)
  - [Ajouter une option CLI](#ajouter-une-option-cli)
  - [Modifier le rendu DOT](#modifier-le-rendu-dot)
  - [Refactorer un étage interne](#refactorer-un-étage-interne)
  - [Corriger un bug](#corriger-un-bug)
  - [Documentation seule](#documentation-seule)
- [Gabarit de plan](#gabarit-de-plan)
- [Commandes de référence](#commandes-de-référence)
- [Portes de qualité](#portes-de-qualité)

---

## Démarrage rapide

Toute modification de flowghetti suit ce cycle :

1. **Planifier** — Documenter quoi et pourquoi, puis découper en étapes atomiques.
2. **Exécuter** — Implémenter chaque étape, en vérifiant au fur et à mesure.
3. **Valider** — Passer les portes de qualité.
4. **Livrer** — Commiter atomiquement (un changement logique = un commit).

**Principe clé :** toujours préférer des commits petits et testables aux gros
commits monolithiques. Si un changement ne peut pas être testé isolément, il
n'est pas encore atomique.

**Discipline de test centrale — les tests golden.** Le pipeline `parse → resolve
→ build → render` est déterministe : pour une fixture Terraform donnée, il
produit un DOT exact. On stocke ce DOT attendu comme **fichier de référence**
(`tests/golden/<cas>.dot`). Un changement de comportement se voit dans le diff du
golden ; un changement qui casse un golden sans le vouloir est un régression.

---

## Vue d'ensemble du processus

### Phase 1 : Planification

Avant d'écrire du code :

- [ ] Relire `DESIGN.md` pour vérifier l'alignement avec les invariants.
- [ ] Déterminer le type de changement (voir ci-dessous).
- [ ] Identifier l'étage du pipeline concerné (`parse`, `resolve`, `build`,
      `render`) — un changement bien cadré touche généralement **un** étage.
- [ ] Découper en étapes atomiques, chacune indépendamment vérifiable.
- [ ] Lister tous les fichiers touchés (code + fixtures + doc).

### Phase 2 : Exécution

Pour chaque étape atomique :

- [ ] Écrire le test **d'abord** quand c'est possible (golden ou unitaire).
- [ ] Implémenter le changement.
- [ ] Lancer la vérification (`cargo test`, ou la porte pertinente).
- [ ] Si la compilation ou clippy échoue, on s'arrête et on corrige avant de
      continuer.
- [ ] Une fois la vérification passée, commiter l'étape.

### Phase 3 : Synchronisation de la doc

Les changements de doc se font **dans le même commit** que le code, jamais après.

**Règle :** si un changement structurel (nouvel étage, nouveau type de nœud,
nouvelle option CLI) est commité sans mise à jour de `DESIGN.md` / `README.md`
dans le même commit, la doc est périmée.

### Phase 4 : Validation & livraison

Avant la livraison finale :

- [ ] `just ci` passe (fmt + clippy + test + build).
- [ ] Tous les goldens sont à jour et intentionnels.
- [ ] Aucune référence périmée dans la doc.
- [ ] Tous les commits sont atomiques et vérifiables isolément.

---

## Types de changement & procédures

### Ajouter un cas de flux ou d'endpoint

Nouvelle forme de flux supportée (ex. un nouveau champ dans `flows`, un nouveau
type de cible). Touche `build` (et parfois `resolve`).

**Étape 1 — Fixture + golden.** Ajouter un cas Terraform minimal sous
`tests/fixtures/<cas>/` qui exerce la nouvelle forme, et le DOT attendu sous
`tests/golden/<cas>.dot`.

Vérification : `cargo test` (le nouveau test échoue tant que le code n'est pas écrit).

Commit : `test(build): add fixture for <cas>`

**Étape 2 — Implémentation.** Gérer la nouvelle forme dans l'étage concerné.

Vérification : `cargo test` (le golden passe) + `cargo clippy --all-targets -- -D warnings`.

Commit : `feat(build): support <cas>`

**Étape 3 — Documentation.** Mettre à jour `DESIGN.md` (modèle de domaine si
nécessaire) et `README.md` (exemples). Même commit que l'implémentation si le
changement est structurel.

Commit : `docs: document <cas>`

---

### Ajouter un niveau de résolution

Nouveau mécanisme de résolution de référence (ex. support des `*.tfvars`,
résolution d'un nouveau type d'expression). Touche `resolve`.

**Étape 1 — Fixture + golden** exerçant la référence à résoudre.

Commit : `test(resolve): add fixture for <référence>`

**Étape 2 — Implémentation** du niveau de résolution, en respectant l'invariant
**best-effort** (une référence non résoluble dégrade en nœud symbolique, jamais
d'erreur fatale) et l'invariant **référence conservée en description**.

Vérification : `cargo test` + clippy.

Commit : `feat(resolve): resolve <référence>`

**Étape 3 — Documentation.** Mettre à jour la section
[Résolution des références](DESIGN.md) si la cascade change.

Commit : `docs: update resolution cascade for <référence>`

---

### Ajouter une option CLI

Nouveau flag ou argument. Touche `cli` (et l'étage qui consomme l'option).

**Étape 1 — Implémentation du flag** dans `cli.rs`, câblé jusqu'à l'étage
concerné.

Vérification : `cargo test` + `cargo run -- --help` (le flag apparaît).

Commit : `feat(cli): add --<flag>`

**Étape 2 — Test** couvrant l'effet du flag (golden avec et sans le flag si
pertinent, ex. `--rankdir`).

Commit : `test(cli): cover --<flag>`

**Étape 3 — Documentation** : `README.md` (section usage).

Commit : `docs: document --<flag>`

---

### Modifier le rendu DOT

Changement de style, de label, de structure du graphe. Touche `render`.

> **Attention :** ce type de changement modifie **tous** les goldens. C'est
> attendu — mais le diff doit être relu intégralement pour vérifier qu'aucun
> changement non voulu ne s'y glisse.

**Étape 1 — Implémentation** du changement de rendu.

**Étape 2 — Régénérer les goldens** (`just bless` ou équivalent), puis **relire
le diff complet**.

Vérification : `cargo test` + relecture humaine du diff des `.dot`.

Commit : `feat(render): <changement>` (goldens régénérés dans le même commit).

---

### Refactorer un étage interne

Changement non observable de l'extérieur (réorganisation, perf, lisibilité).
Ne change **aucun** golden.

**Étape 1 — Refactor.** Modifier le code sans toucher au comportement.

Vérification : `cargo test` (tous les goldens **inchangés**) + clippy.

Commit : `refactor(<étage>): <quoi>`

> Si un golden change après un « refactor », ce n'était pas un refactor : soit
> il y a un bug, soit c'est un changement de comportement à traiter comme tel.

---

### Corriger un bug

**Étape 1 — Test de régression.** Reproduire le bug avec une fixture/golden ou un
test unitaire qui **échoue** sur le code actuel.

Commit : `test: reproduce <bug>`

**Étape 2 — Correction.** Le test passe.

Vérification : `cargo test` + clippy.

Commit : `fix(<étage>): <bug>`

---

### Documentation seule

Typos, clarifications, exemples. N'affecte pas le code.

**Étape 1 — Éditer** les `.md` concernés.

Commit : `docs: <quoi>`

---

## Gabarit de plan

À remplir **avant** de coder.

```markdown
## Plan : [Titre]

**Type :** [cas de flux | niveau de résolution | option CLI | rendu | refactor | bug | doc]

**Objectif :** [Ce qu'on cherche à obtenir]

**Pourquoi :** [Motivation]

**Étage(s) concerné(s) :** [parse | resolve | build | render | cli]

### Fichiers touchés
- [ ] `src/...`
- [ ] `tests/fixtures/...`
- [ ] `tests/golden/...`
- [ ] `DESIGN.md` / `README.md`

### Étapes atomiques

#### Étape 1 : [Titre]
**Description :** ...
**Fichiers :** ...
**Vérification :** `commande`
**Commit :** `type(scope): message`

#### Étape 2 : ...

### Portes de qualité
- [ ] `just ci` passe
- [ ] Goldens à jour et intentionnels
- [ ] Doc synchronisée
- [ ] Commits atomiques
```

---

## Commandes de référence

```bash
# Environnement de dev (toolchain Rust, clippy, rustfmt, just, graphviz)
nix develop

# Chaîne CI complète
just ci

# Individuellement
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release

# Régénérer les fixtures golden après un changement de rendu intentionnel
just bless

# Essai manuel sur une fixture
cargo run -- tests/fixtures/<cas> | dot -Tsvg > /tmp/schema.svg
```

---

## Portes de qualité

Tout changement doit passer ces portes avant d'être considéré comme terminé.

### Porte 1 — Format

```bash
cargo fmt --check
```

### Porte 2 — Lint

```bash
cargo clippy --all-targets -- -D warnings
```

Aucun warning toléré.

### Porte 3 — Tests (dont goldens)

```bash
cargo test
```

Tous les tests passent. Un golden qui change doit l'être **intentionnellement**
(régénéré via `just bless` et relu dans le diff). Un golden qui change par
accident est un blocage dur.

### Porte 4 — Build

```bash
cargo build --release
```

### Porte 5 — Intégrité de la doc

Pour tout changement structurel (nouvel étage, type de nœud, option CLI) :
`DESIGN.md` et `README.md` sont à jour **dans le même commit**.

### Porte 6 — Atomicité & traçabilité

- Chaque commit = exactement un changement logique.
- Messages `type(scope): message` (`feat`, `fix`, `refactor`, `chore`, `docs`,
  `test` ; scope = `parse`, `resolve`, `build`, `render`, `cli`).
- Chaque commit est vérifiable isolément (toutes les portes passent pour ce
  commit seul).

---

**Dernière mise à jour :** 2026-06-11
**Statut :** Actif
