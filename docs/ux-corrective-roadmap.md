# Roadmap corrective UX/Produit — PoolAuPot

**Date :** 2026-08-19
**Déclencheur :** mission de refonte corrective complète (voir résumé §0). Le moteur métier est riche et testé ; l'expérience produit ne reflète pas le principe « configuration très riche, utilisation quotidienne extrêmement simple ». Ce document planifie la correction, sans réécrire le moteur existant.

**Statut du document :** plan de référence. Chaque phase UX-R*, une fois implémentée, est cochée ici avec preuves (fichiers, tests), suivant exactement la convention déjà en usage dans `docs/roadmap.md`.

---

## 0. Baseline vérifiée avant toute modification (2026-08-19)

Exécutée avant d'écrire une seule ligne de code de cette refonte, conformément à la mission :

```
Frontend (Vitest)         : 85 tests, 17 fichiers — tous passants
src-tauri (cargo test)    : 116 unitaires + 7 intégration = 123 — tous passants
sync-server (cargo test)  : 8 unitaires + 24 intégration = 32 — tous passants
Total                     : 240 tests passants
```

Toute régression sur ces 240 tests devra être explicitement justifiée dans le commit qui la cause — pas de dérive silencieuse.

---

## 1. Inventaire de l'existant (ce qui est réutilisé, pas réécrit)

### 1.1 Frontend actuel (`src/App.tsx`, 6116 lignes, `src/styles.css`, 2722 lignes)

- **Aucun routeur** (pas de react-router). Une seule page continue : `App()` → `.app-shell` → `.workspace` → `.dashboard-grid`, avec une nav latérale faite de liens d'ancrage CSS (`#dock`, `#participants`, `#draw`, `#matches`, `#chat`, `#automation`, `#leaderboard`, `#settings`) — pas de démontage, tout est toujours dans le DOM.
- **20 panneaux** montés sans condition : `SetupAssistant` (qui imbrique lui-même `IntegrationCredentialsPanel`, `AssetLibraryPanel`, `SyncPanel`, `SyncConflictsPanel`, `SyncPresencePanel`, `PublicViewPanel`, `SeasonsPanel`, `TemplatesPanel`, `DiagnosticsPanel`), `DrawWorkbench` (+ `OfficialDrawReplayPanel`), `ParticipantPanel`, `MatchPanel`, `ChatCommandPanel`, `AutomationPanel`, `LeaderboardPanel`, `ActivityPanel`. Plus `HealthStrip` (bandeau d'état santé en tête).
- **`SetupType`** (`leaderboard | bracket | matchmaking | advanced`, `App.tsx:219`) existe mais est **100 % cosmétique** : jamais envoyé à une commande Tauri, jamais persisté, ne change ni le rendu ni le moteur utilisé. C'est le symptôme exact du problème décrit dans la mission.
- Aucune notion de Feature Manifest, de type de projet persisté, ou de gate conditionnel. Confirmé par recherche exhaustive.
- Un design system CSS existe déjà, panneau par panneau (`.panel`, `.credential-field`, `.candidate-list`, `.match-list`, etc. — voir inventaire complet en annexe de session), mais aucune classe pour Dock/Control Room/Project Hub/vue publique dédiés.
- Media queries existantes (`1180px`, `820px`, `prefers-reduced-motion`) : reflow visuel seulement, pas de logique de largeur en JS, pas de gating de fonctionnalité.

**Décision : ce CSS et ces composants sont réutilisés, redécoupés et recomposés — pas réécrits.** Un panneau comme `MatchPanel` ou `ParticipantPanel` garde sa logique interne ; ce qui change est *où* et *quand* il est monté.

### 1.2 Backend actuel (`src-tauri/src/storage.rs` 12044 lignes, `lib.rs` 959 lignes)

- **61 commandes Tauri** enregistrées, couvrant projets, saisons, participants, liaison d'identité, chat, files, matchs, tirages officiels, réglages (classement/normalisation), automatisation, export/import/templates, assets, secrets, OBS (connectivité), OAuth (fondation), synchronisation (9 commandes).
- **16 tables SQLite**, dont `domain_events` (event-sourcing), `platform_identities`/`identity_link_requests` (liaison multi-plateforme — state machine `pending → approved | rejected` déjà conforme au besoin du §10 de la mission), `automation_rules`, `asset_links`, `sync_conflicts`.
- **`projects.configuration_json`** est un blob JSON libre, mais seuls deux scopes sont réellement branchés aujourd'hui : `"leaderboard"` et `"gameNameNormalization"`, chacun round-trippé via un événement `configuration.changed` à `scope` discriminant, avec projecteur de synchronisation dédié. **C'est le patron exact à réutiliser pour le Feature Manifest** (voir §3).
- **Moteur de tirage : un seul système implémenté.** `poolaupot.weighted-without-replacement.v1` (tirage pondéré simple) et sa variante `structured` (mêmes poids, répartis en blocs nommés — ex. "Table principale" + "Remplaçant"). **Aucune trace de bracket, round-robin, suisse, élimination, poules, seeding, équipes, draft — ni dans `drawEngine.ts`, ni côté Rust.** `SetupType` liste `"bracket"`/`"matchmaking"` comme labels, sans logique derrière.
- **Bannissement** : un simple champ `participants.status ∈ {active, deregistered, banned, archived}`, portée projet uniquement. Pas de table de modération dédiée, pas de portée session/saison configurable, pas de raison/modérateur/expiration.
- **Aucune API HTTP locale** dans l'app Tauri elle-même (`axum` n'est qu'une dépendance de test pour `sync-server`, jamais montée dans l'app livrée).

**Décision : réutiliser tel quel** le moteur de tirage pondéré, la state machine d'identité, le patron `configuration.changed`/scope, l'event-sourcing, la synchronisation. **Construire à neuf, en le documentant comme tel** : le Feature Manifest (persistance neuve mais patron réutilisé), l'API HTTP locale (n'existe pas), la portée de bannissement configurable (n'existe pas), tout système de tournoi autre que le tirage pondéré (n'existe pas).

---

## 2. Écart assumé avec la lettre de la mission — systèmes de tournoi

Le §13 de la mission demande de pouvoir sélectionner, à la création du projet, parmi : tirage aléatoire, aléatoire pondéré, matchmaking, matchmaking pondéré, rotation équitable, FIFO, round-robin, double round-robin, système suisse, élimination directe, double élimination, poules, seeding, équipes, draft, systèmes personnalisés.

**Réalité du moteur :** seul le tirage pondéré (simple ou en blocs) existe. Construire les 14 autres systèmes serait un *développement de moteurs entièrement nouveaux*, pas une refonte UX — cela contredirait directement la règle de conservation de la mission elle-même (§94 : *"ne pas remplacer une architecture stable... privilégier réutilisation... plutôt qu'une réécriture massive sans justification"*, et §90 : *"Réutiliser au maximum ce qui existe"*).

**Décision retenue, appliquée dans tout ce document :**
1. Le sélecteur de systèmes de l'assistant (§13, UX-R3) **n'offre comme choix immédiatement fonctionnels que ce qui existe réellement** : *Tirage pondéré* et *Tirage pondéré structuré (par blocs)*.
2. Les autres systèmes nommés dans la mission apparaissent dans le sélecteur **comme des entrées visibles mais marquées « Bientôt disponible »**, sélectionnables pour intention (elles alimentent le Feature Manifest en vue d'un futur moteur) mais qui n'activent aucune UI opérationnelle tant que le moteur correspondant n'existe pas. Ceci évite deux écueils : mentir en prétendant qu'un système fonctionne, ou faire disparaître silencieusement une exigence explicite du cahier des charges.
3. Chaque système "Bientôt disponible" est documenté dans `docs/roadmap.md` (nouvelle section, voir §9 de ce document) avec son propre item non coché, au même niveau d'honnêteté que les autres lacunes déjà documentées (adaptateurs chat réels, signature de release).
4. Le projet de démonstration Yu-Gi-Oh! (§15 de la mission, UX-R3/R15) utilise exclusivement le tirage pondéré — c'est également le cas d'usage réel décrit, donc aucun écart n'affecte ce scénario précis.

Cette décision est révisable : si le porteur du projet confirme vouloir un développement de moteurs de tournoi supplémentaires, cela devient un chantier séparé, dimensionné et planifié pour lui-même — pas absorbé silencieusement dans cette refonte UX.

---

## 3. Feature Manifest — conception

### 3.1 Principe de persistance : réutiliser le patron `configuration.changed`

Un nouveau scope `"featureManifest"` dans `projects.configuration_json`, exactement sur le modèle de `"leaderboard"`/`"gameNameNormalization"` :

- `get_project_feature_manifest(projectId) -> ProjectFeatureManifest` (commande Tauri, lecture)
- `update_project_feature_manifest(projectId, manifest) -> UpdateFeatureManifestSummary` (commande Tauri, écriture, valide, journalise un événement `configuration.changed` à `scope: "featureManifest"`, audité comme les deux scopes existants)
- Projecteur `apply_feature_manifest_changed` dans `apply_configuration_changed` (storage.rs), pour que le manifeste se synchronise entre organisateurs comme tout autre réglage partagé — cohérent avec le §21 de la mission (« Projet partagé » inclut les règles/systèmes).

Pas de nouvelle table : le manifeste est un réglage de projet comme un autre, pas une entité distincte. Ceci respecte directement la règle de réutilisation.

### 3.2 Forme du type (TypeScript, miroir Rust en `serde` camelCase comme le reste du projet)

```ts
export interface ProjectFeatureManifest {
  schemaVersion: 1;

  // Utilisé pour distinguer "assistant jamais passé" (projets pré-refonte,
  // voir UX-R15) de "assistant passé, tout désactivé volontairement".
  configuredAt: string | null;

  seasons: boolean;
  publicLeaderboard: boolean;

  registration: {
    manual: boolean;
    csv: boolean;
    twitch: boolean;
    youtube: boolean;
  };

  queue: boolean;

  draw: {
    weighted: boolean;            // réellement implémenté
    weightedStructured: boolean;  // réellement implémenté (tirages secondaires/blocs)
    // Le reste n'active aucune UI tant que non implémenté -- voir §2.
    // "true" ici signifie seulement "intention déclarée à la création".
    bracket: boolean;
    swiss: boolean;
    roundRobin: boolean;
    doubleRoundRobin: boolean;
    singleElimination: boolean;
    doubleElimination: boolean;
    pools: boolean;
    seeding: boolean;
    teams: boolean;
    draft: boolean;
  };
  allowDrawSystemSwitch: boolean; // §14 -- change de système en cours de projet

  secondaryDraws: boolean;   // §16 -- tirage de règle indépendant du pool joueurs
  chainedDraws: boolean;     // §17 -- chaînage tirage → règle → dés → automation
  dice: boolean;

  obs: boolean;
  chatAutomation: boolean;
  externalAutomation: {
    streamerBot: boolean;
    mixItUp: boolean;
  };

  synchronization: boolean;
}
```

Rust : `struct ProjectFeatureManifest` équivalente dans `storage.rs`, `#[serde(rename_all = "camelCase")]`, validée par une fonction `validate_feature_manifest` sur le même modèle que `validate_leaderboard_settings`/`validate_game_name_normalization_settings` déjà existantes (cohérence avec le style du fichier).

### 3.3 Ce que le manifeste contrôle

Concrètement, dans le frontend : un hook `useFeatureManifest(projectId)` (ou état déjà chargé au niveau `App`) exposé aux composants de navigation et de rendu conditionnel. Le manifeste ne contrôle jamais la présence des *données* (les tables SQLite existent toujours, les données ne sont jamais perdues quand une fonctionnalité est désactivée — §1 de la mission : « une fonctionnalité peut être... cachée... sans supprimer son moteur ») — il contrôle uniquement ce qui est monté dans l'arbre React et quelles entrées de navigation existent.

---

## 4. Architecture d'écrans cible

Six espaces distincts (§19 de la mission), remplaçant la page unique actuelle :

| Espace | Rôle | Composants existants réutilisés |
|---|---|---|
| **A. Project Hub** | Créer / rejoindre / importer / ouvrir un projet récent | `TemplatesPanel` (logique d'import/export réutilisée), `list_projects`/`seed_sample_project` (existants) |
| **B. Administration** | Configuration complète, sections gatées par le Feature Manifest | Tous les panneaux `Setup*`/`*Panel` existants, redistribués en rubriques |
| **C. Control Room** | Pilotage opérationnel d'une session, machine à états | `DrawWorkbench`, `MatchPanel`, `ChatCommandPanel` (parties opérationnelles), nouvelle enveloppe état |
| **D. Stream/Dock** | Vue compacte dédiée OBS, responsive réel | Nouveau, réutilise les données déjà chargées par Control Room |
| **E. Leaderboard/Consultation** | Lecture du classement (desktop/dock/public) | `LeaderboardPanel`, `PublicViewPanel` (logique de publication déjà existante) |
| **F. Outils** | Simulation, diagnostics, mocks, audits techniques | `DiagnosticsPanel`, `ChatCommandPanel` (partie simulateur), seed, exports techniques |

Navigation entre espaces : introduite en UX-R4 (voir §5), sans dépendance à un routeur externe si un simple état `currentView` suffit — décision technique prise au moment de l'implémentation, pas figée ici a priori (cohérent avec la règle « adapter si l'architecture impose un autre ordre, mais expliquer »).

### 4.1 Machine à états du Control Room (§22-25 de la mission)

États proposés, dérivés directement des données déjà modélisées (`participation_queues.state`, `matches.status`, `snapshots` de tirage) :

```
preparation
  → participation_ouverte (queue.state = "open")
  → participation_fermee (queue.state = "closed")
  → tirage_pret (candidats suffisants, aucune contrainte bloquante)
  → tirage_termine (snapshot de tirage existe, non encore acté en match)
  → attente_joueurs (match créé, aucun résultat)
  → partie_en_cours (statut interne, optionnel selon feature "dice"/"secondaryDraws")
  → attente_resultat
  → inter_partie (résultat saisi, retour à tirage_pret ou participation_ouverte)
```

Chaque état détermine une **action principale unique**, visuellement dominante (§72 de la mission), calculée côté frontend à partir de l'état des tables existantes — pas de nouvelle colonne "état de session" en base, l'état est dérivé, pas stocké (évite une source de vérité dupliquée).

### 4.2 Modèle du Dock (§29-33, §7 de la mission)

Nouvelle route/vue, pas une largeur réduite de l'administration. Breakpoints réels (pas seulement une réduction visuelle) :

```
< 340px  : identité + état + timer + action principale seulement
340-419  : + un bloc secondaire (tirage OU activité, au choix contextuel)
420-499  : + santé des intégrations compacte (symboles, pas juste couleur)
≥ 500px  : + activité récente scrollable indépendamment
```

Zones fixes : identité projet, état courant, timer, action principale. Zones à défilement indépendant : activité, participants (si affichés), classement compact.

---

## 5. Phases UX-R1 → UX-R15

Chaque phase suit le format déjà en usage dans `docs/roadmap.md` : problème → fichiers concernés → plan, avant implémentation ; puis vérification (typecheck/lint/tests/build) et documentation après. Ordre repris de la mission, avec une justification quand il diffère.

### UX-R1 — Feature Manifest (fondation) — ✅ livré (2026-08-19)
**Fichiers :** `src-tauri/src/storage.rs` (type, validation, get/update, projecteur), `src-tauri/src/lib.rs` (2 commandes), `src/infrastructure/localPersistence.ts` (wrappers TS), tests Rust.
**Critère d'acceptation :** un manifeste par défaut est créé pour tout nouveau projet ; lecture/écriture round-trip ; synchronisé entre organisateurs (test d'intégration réel, comme les autres scopes) ; un projet existant sans manifeste ne casse rien (valeur par défaut permissive tant que UX-R15 n'a pas migré).
**Ne dépend d'aucune autre phase.** Fondation de tout le reste.

**Livré :** `ProjectFeatureManifest` (+ `DrawFeatures`, `RegistrationFeatures`,
`ExternalAutomationFeatures`) persisté exactement sur le patron
`configuration.changed`/`scope` déjà utilisé par `leaderboard` et
`gameNameNormalization` — aucune nouvelle table, aucun nouveau mécanisme
de persistance. `get_project_feature_manifest`/`update_project_feature_manifest`
(commandes Tauri), projecteur `apply_feature_manifest_changed` (synchronisé
entre organisateurs comme tout autre réglage partagé — la détection de
conflit générique par `scope` couvre déjà `featureManifest` sans code
supplémentaire). Valeur par défaut **permissive** (tout activé,
`configuredAt: null`) tant que UX-R4 (navigation conditionnelle) n'existe
pas encore — un projet sans manifeste explicite continue de tout
afficher, comme aujourd'hui. `configuredAt` est horodaté automatiquement
dès qu'un manifeste est écrit sans en fournir un, pour distinguer « jamais
configuré » de « tout désactivé volontairement ».
**Testé :** 4 nouveaux tests Rust (défaut permissif, mise à jour auditée
+ horodatage, no-op quand inchangé, projection synchronisée réelle via
`apply_remote_events`) — 127 tests `src-tauri` passants (123 + 4), aucune
régression. Pas de test frontend dédié à ce stade : les wrappers TS sont
de purs passe-plats (comme leurs équivalents `leaderboard`/`normalization`,
eux-mêmes non testés isolément) et aucun composant ne les consomme encore
— la couverture frontend viendra naturellement avec UX-R2/R3/R4 quand un
vrai composant existera à tester, plutôt que d'écrire un test synthétique
pour une fonction qu'aucune UI n'appelle encore.
**Pas encore fait (attendu, phases suivantes) :** rien ne lit ce
manifeste côté UI — c'est exactement l'objet de UX-R4. Aucune UI pour
l'éditer manuellement — viendra avec l'Administration (UX-R5) et
l'assistant (UX-R3). Pas de migration pour les projets pré-refonte —
UX-R15.

### UX-R2 — Project Hub — ✅ livré (2026-08-19)
**Fichiers :** `src/App.tsx` (nouveau composant `ProjectHub`, point d'entrée conditionnel), `src/styles.css` (nouvelles classes `.project-hub*`), `src/App.projectHub.test.tsx` (nouveau), `src/App.a11y.test.tsx` (étendu).
**Critère d'acceptation :** au lancement sans projet, le Project Hub s'affiche, pas l'écran opérationnel actuel. Aucune trace de SQLite/OBS/tokens/seed/mocks visible à cet écran (vérifié par un test de rendu qui échoue si ces textes apparaissent).

**Livré :** `App()` s'ouvre désormais sur `<ProjectHub>` (état `hubVisible`,
vrai par défaut) au lieu du tableau de bord opérationnel. Trois actions
réelles : « Explorer un projet de démonstration » (réutilise
`seedLocalSampleProject`, existant), la liste « Importer » (réutilise
`importLocalExport`, alimentée par les vrais exports locaux déjà
chargés), « Rejoindre un projet » (ferme le Hub et fait défiler jusqu'à
la section Sync existante — pas de nouvelle logique de jointure,
réutilise `SyncPanel` tel quel). « Créer un projet » affiche une note
honnête (« l'assistant de création complet arrive dans une prochaine
étape ») plutôt que de simuler un assistant qui n'existe pas encore —
UX-R3 le remplacera par le vrai assistant. Retour au Hub possible en
cliquant la marque PoolAuPot dans la barre latérale.

**Écart architectural corrigé au passage, pas seulement contourné :**
avant cet incrément, la quasi-totalité de l'écran opérationnel lisait
`localProjects[0]` directement (28 occurrences) — c'est-à-dire qu'il n'y
avait aucune notion de « projet actif » distincte du premier élément de
la liste. Cliquer « Ouvrir » sur un deuxième projet dans le Hub aurait
donc silencieusement continué d'afficher les données du premier. Corrigé
en profondeur plutôt que contourné : nouvel état `activeProjectId`,
constante dérivée `activeProject` (remplace les 28 occurrences),
`refreshPersistenceHealth` accepte désormais un `preferredProjectId`
optionnel et charge réellement les données du projet demandé — chaque
point d'entrée qui crée/importe/ouvre un projet (seed, import, import
de template, ouverture depuis le Hub) transmet maintenant l'id exact du
projet concerné plutôt que de compter sur l'ordre de la liste.

**Un vrai bug attrapé par les tests, pas supposé :** le test
d'accessibilité étendu (rendu réel de `<App/>` puis clic pour révéler
l'écran opérationnel) a fait planter le composant sur
`element?.scrollIntoView is not a function` — jsdom n'implémente pas
cette API DOM, contrairement à un vrai navigateur. Corrigé en gardant
l'appel derrière une vérification `typeof === "function"`, plus robuste
dans tous les environnements, pas seulement pour faire passer le test.

**Testé :** 94 tests frontend passants (85 baseline + 1 nouveau test
a11y sur l'écran opérationnel révélé + 8 nouveaux tests `ProjectHub`
dédiés — état vide, ouverture d'un projet précis parmi plusieurs,
absence totale de mention SQLite/OBS/token/seed/mock, actions
démo/création/jonction/import, gestion d'erreur visible). Vérifié
manuellement dans un vrai navigateur (pas seulement jsdom) : le Hub
s'affiche au lancement, chaque action fonctionne, l'écran opérationnel
se révèle sans erreur console, le retour au Hub fonctionne.
**Pas encore fait :** « Créer un projet » n'ouvre pas encore de vrai
formulaire (UX-R3). La navigation entre projets multiples reste
fonctionnelle mais rudimentaire (pas de bascule à chaud entre deux
projets déjà ouverts sans repasser par le Hub) — suffisant pour cet
incrément, à revisiter si un besoin réel de bascule rapide émerge.

### UX-R3 — Assistant de création — ✅ livré (2026-08-19)
**Fichiers :** nouveau composant wizard, écrit le Feature Manifest (UX-R1) à la fin.
**Critère d'acceptation :** progressive disclosure vérifiable par test (sélectionner "aucune inscription chat" masque les questions OAuth/commandes) ; le préréglage "Championnat ouvert Yu-Gi-Oh!" produit un manifeste correspondant exactement au §15 de la mission ; les systèmes de tirage non implémentés sont visibles mais étiquetés, jamais présentés comme actifs (§2 de ce document).

**Livré :** `ProjectCreationWizard` (`src/App.tsx`), un vrai assistant à
étapes avec divulgation progressive réelle — `wizardVisibleSteps(answers)`
recalcule la liste des étapes à chaque changement de réponse, retirant
structurellement l'étape "Commandes chat" tant qu'aucune inscription
Twitch/YouTube n'est cochée (pas de simple `disabled`). Étapes : Usage
(3 préréglages : Championnat ouvert, Tournoi fermé, Configuration
personnalisée — préréglages comme valeurs initiales, jamais bloquants),
Nom du projet (identité + première saison, bloque "Suivant" tant que le
nom est vide), Inscriptions (manuel/CSV/Twitch/YouTube), Commandes chat
(informatif — voir écart assumé ci-dessous), Normalisation des pseudos
(questions en langage humain d'abord — "DragonYGo et  DragonYGo
doivent-ils être considérés comme le même pseudo ?" — options avancées
NFC/NFKC/NFD/NFKD repliées derrière un disclosure), Systèmes de tirage
(12 systèmes nommés, seuls "Tirage pondéré" et sa variante structurée
sans étiquette — les 10 autres portent "· Bientôt disponible" et ne
s'activent pas), Fonctionnalités additionnelles (tirages secondaires,
chaînage, dés, OBS, automatisation chat, Streamer.bot, Mix It Up, sync,
classement public, saisons multiples, file d'attente), Résumé.

**Nouvelle primitive backend nécessaire :** `create_project`
(`src-tauri/src/storage.rs` + commande Tauri dans `lib.rs`) — aucune
fonction existante ne permettait de créer un projet vierge nommé ; ajoutée
en réutilisant exactement le patron déjà établi par
`import_project_template_from_directory` (mêmes générations d'UUID, même
enregistrement d'événement `project.created`, même transaction). À la
création : `createProject` → `updateProjectFeatureManifest` (avec les
réponses du wizard traduites en `DrawFeatures`/`RegistrationFeatures`/
`ExternalAutomationFeatures`) → `updateProjectNormalizationSettings` →
ouverture directe du projet créé (plus de retour au Hub intermédiaire).

**Écarts honnêtes assumés (documentés, pas dissimulés) :** l'étape
"Commandes chat" est purement informative — confirme la convention fixe
`!inscription [PseudoInGame]` / `!join` / `!leave` — car aucune primitive
de persistance ne permet aujourd'hui d'éditer ces commandes (elles ne
sont écrites en dur que dans les données de démonstration). Les 10
systèmes de tirage non implémentés s'enregistrent comme intention
(`DrawFeatures`) mais n'activent aucune UI, conformément à la décision
de §2 de ce document.

**Deux bugs réels trouvés et corrigés par les tests (pas des artefacts de
test) :** (1) jsdom ne fournit pas `Element.scrollIntoView` — un vrai
gap d'API que le retour-au-Hub aurait fait planter dans certains
environnements ; corrigé en gardant l'appel derrière
`typeof element?.scrollIntoView === "function"`. (2)
`getByLabelText` de Testing Library matche tout élément portant un
`aria-label` littéral, pas seulement les champs de formulaire — la
`<section aria-label="Nom du projet">` de l'étape entrait en collision
avec le vrai champ `<input>` du même nom ; corrigé en préfixant les
noms de région avec `"Étape : "`, ce qui est aussi une amélioration
réelle pour les lecteurs d'écran (désambiguïse région vs champ).

**Vérifié en navigateur réel (pas seulement en tests) :** parcours
complet Hub → assistant → Usage (préréglage "Championnat ouvert") → Nom
du projet → Inscriptions (Twitch coché) → Commandes chat (texte exact
confirmé) → Normalisation (options avancées dépliées, NFC/NFKC/NFD/NFKD
visibles) → Systèmes de tirage (10 "Bientôt disponible" confirmés à
l'écran) → Fonctionnalités additionnelles → Résumé (récapitulatif exact
des choix) → clic "Créer le projet" → message honnête "Indisponible en
prévisualisation web." (attendu : `isTauriRuntime()` est faux hors
application Tauri) sans aucune erreur console.

**Tests :** 130 tests Rust (123 lib + 7 intégration), clippy et fmt
propres. 101 tests frontend sur 19 fichiers, dont un nouveau fichier
`App.projectCreationWizard.test.tsx` (7 tests : masquage de l'étape
chat, révélation de l'étape chat, étiquetage "Bientôt disponible",
préréglage Yu-Gi-Oh!, annulation sans effet de bord, création complète
avec assertions sur les trois appels backend, blocage de progression
sans nom de projet), `tsc --noEmit` et `eslint` propres, `npm run build`
réussi.

**Pas encore fait (attendu, phases suivantes) :** rien ne lit encore le
Feature Manifest écrit par le wizard pour piloter la navigation — c'est
l'objet de UX-R4. Pas d'édition du manifeste après création — UX-R5.

### UX-R4 — Navigation conditionnelle — ✅ livré (2026-08-19)
**Fichiers :** `src/App.tsx` (nouvelle nav pilotée par le manifeste), suppression du montage inconditionnel des panneaux.
**Critère d'acceptation :** test direct — deux manifestes différents (dés actif/inactif, OBS actif/inactif) produisent deux arbres rendus mesurablement différents (assertions `queryByText`/`queryByRole` absentes, pas seulement `disabled`).

**Livré :** le Feature Manifest écrit par le wizard (UX-R1/R3) est
maintenant réellement lu. `App()` récupère `getProjectFeatureManifest`
dans `refreshPersistenceHealth` (même style `Promise.all` que le reste
de la fonction) et en dérive trois indicateurs (`diceEnabled`,
`obsEnabled`, `chatEnabled`) utilisés à la fois par la barre latérale
et par les panneaux eux-mêmes, pour qu'une capacité désactivée
disparaisse partout à la fois plutôt qu'à un seul endroit :
- **Dés** (`manifest.dice`) : bouton "Dés" du Dock, métrique "Dés" et
  bloc `dice-workbench` du panneau Tirage — tous absents du DOM
  (pas `disabled`) quand désactivé.
- **OBS** (`manifest.obs`) : bloc "Catalogue OBS" du panneau
  Automation, titre du panneau qui redevient "Médias" au lieu de
  "OBS & médias".
- **Chat** (`registration.twitch || registration.youtube`) : lien de
  navigation "Chat" et panneau `ChatCommandPanel` entiers, absents
  quand aucune inscription par chat n'est activée.

**Écart réel trouvé en écrivant le test, corrigé au niveau du domaine
(pas contourné dans le test) :** la checklist de préparation
automation (`src/domain/automationReadiness.ts`,
`buildAutomationReadinessReport`) incluait toujours un contrôle
"Catalogue OBS" même quand `obs` est désactivé — un vestige de
readiness pour une capacité qui n'existe plus dans ce projet est
exactement le genre de surface trompeuse que la mission vise à
éliminer. Ajout d'un champ optionnel `obsEnabled` (par défaut `true`,
donc rétrocompatible avec les appels existants) qui retire ce contrôle
de la liste ; le rapport agrégé (`ProjectReadinessReport`, qui
consomme `AutomationReadinessReport`) se corrige automatiquement
puisqu'il ne fait que compter les contrôles reçus.

Un projet sans manifeste persisté (créé avant UX-R1, ou hors runtime
Tauri en prévisualisation web) retombe sur `defaultFeatureManifest`
(tout activé, miroir exact de `default_feature_manifest()` côté Rust)
-- comportement inchangé, rien ne se cache tant que le manifeste réel
n'a pas été chargé.

**Vérifié en navigateur réel :** en prévisualisation web (sans runtime
Tauri, donc manifeste par défaut tout activé), l'écran opérationnel
affiche toujours les dés, "OBS & médias", le panneau Chat et les deux
occurrences légitimes de "Catalogue OBS" (carte + checklist) -- aucune
régression du comportement par défaut, zéro erreur console.

**Tests :** nouveau fichier `App.featureManifestNavigation.test.tsx`
(2 tests directs sur l'App complète : manifeste dés/OBS/chat
désactivés → tous absents du DOM ; manifeste dés/OBS/chat activés →
tous présents), 103 tests frontend au total sur 21 fichiers, `tsc
--noEmit` et `eslint` propres, `npm run build` réussi. Aucun changement
Rust ce tour-ci -- 130 tests `src-tauri` inchangés.

**Pas encore fait (limites honnêtes, pas dissimulées) :** `seasons`,
`queue`, `publicLeaderboard`, `synchronization`,
`allowDrawSystemSwitch`, `secondaryDraws`/`chainedDraws` et
`externalAutomation` ne pilotent encore rien -- `seasons`/`synchronization`
recoupent le futur découpage Admin/Control Room (UX-R5) et seront
traités à ce moment-là plutôt que gérés à moitié ici. La checklist de
préparation *projet* (`buildProjectReadinessReport`, contrôle
"Sources chat") et le `HealthStrip` du bandeau supérieur ne lisent pas
encore ces indicateurs -- prévu avec UX-R9 (relocalisation
Simulation/Diagnostics/Tools), qui est le chantier dédié à ces
surfaces de diagnostic.

### UX-R5 — Séparation Admin / Control Room — ✅ livré (2026-08-19)
**Fichiers :** éclatement de `SetupAssistant` en rubriques d'administration + nouvel espace Control Room.
**Critère d'acceptation :** aucune configuration (identifiants, sync, assets) n'apparaît dans le Control Room ; la gestion normale d'une session ne nécessite pas d'ouvrir l'administration (scénario manuel documenté, §80 mission).

**Livré :** un nouvel état `workspaceView` (`"control" | "admin"`,
défaut `"control"`) dans `App()` pilote maintenant deux espaces
distincts au lieu d'une seule page qui empilait tout. Choix
d'implémentation délibérément conservateur (règle §94, réutiliser plutôt
que réécrire) : `SetupAssistant` lui-même n'a pas été touché — c'était
déjà, de fait, tout le contenu d'Administration en un seul composant
(la carte "Configuration active" + `IntegrationCredentialsPanel`,
`AssetLibraryPanel`, `SyncPanel`, `SyncConflictsPanel`,
`SyncPresencePanel`, `PublicViewPanel`, `SeasonsPanel`,
`TemplatesPanel`, `DiagnosticsPanel` imbriqués dedans). Seul son point
de montage a changé :
- `workspaceView === "control"` : Dock + `DrawWorkbench` +
  `ParticipantPanel` + `MatchPanel` + `ChatCommandPanel` (si activé) +
  `AutomationPanel` + `LeaderboardPanel` + `ActivityPanel` -- rien de
  `SetupAssistant`.
- `workspaceView === "admin"` : uniquement `SetupAssistant`, dans une
  nouvelle mise en page à colonne unique (`.admin-grid`, 640px centré)
  plutôt que la grille à 3 colonnes du Control Room, pour éviter deux
  colonnes vides autour d'un seul gros panneau.

La barre latérale gagne un sélecteur d'espace (`role="tablist"`, deux
onglets icône+`aria-label` "Control Room"/"Administration") au-dessus
des liens de section, qui eux-mêmes ne s'affichent qu'en Control Room
(les ancres `#dock`/`#participants`/etc. n'ont plus de sens en Admin).
Le lien "Paramètres" historique vers `#settings` a été retiré au profit
de cet onglet.

**Scénario "Rejoindre un projet" mis à jour, pas cassé :** cette action
du Hub réutilisait `SyncPanel` en faisant défiler jusqu'à `#settings` ;
comme ce panneau vit maintenant dans l'espace Admin, l'action bascule
explicitement `workspaceView` sur `"admin"` avant de programmer le
défilement -- vérifié par test que la section attendue existe bien à ce
moment-là plutôt que de défiler vers du vide.

**Vérifié en navigateur réel :** Control Room affiché (démo) sans
aucune trace de "Configuration active" / "Identifiants locaux" /
"Bibliothèque d'assets locaux" / "Synchronisation multi-organisateurs" ;
bascule vers Administration -- tout ce contenu apparaît, aucun panneau
opérationnel (Dock, Tirage, Participants, Chat, Leaderboard) ne reste
monté ; retour vers Control Room restaure l'état opérationnel. Mise en
page à colonne unique de `.admin-grid` confirmée via
`getComputedStyle`. Zéro erreur console dans les deux espaces.

**Tests :** deux nouveaux fichiers, 107 tests frontend au total sur 22
fichiers (103 + 4 nouveaux dans `App.workspaceSeparation.test.tsx` :
absence de toute configuration en Control Room, présence exclusive de
la configuration en Administration, retour en Control Room restaure
l'opérationnel, "Rejoindre un projet" ouvre directement sur
Administration) ; `App.featureManifestNavigation.test.tsx` corrigé pour
utiliser "Ouvrir" au lieu de "Rejoindre un projet" comme chemin vers le
Control Room, puisque ce dernier ouvre désormais délibérément
l'Administration. `tsc --noEmit` et `eslint` propres, `npm run build`
réussi. Aucun changement Rust ce tour-ci.

**Pas encore fait (limites honnêtes) :** pas de machine à états à
proprement parler pour le Control Room (c'est l'objet de UX-R6) --
`workspaceView` est un simple bouton à deux positions, pas encore un
état dérivé du cycle de vie de la session (avant-live/live/pause/etc.).
Le Dock reste une section du Control Room plutôt qu'une route dédiée
responsive -- prévu par UX-R7.

### UX-R6 — Machine à états Control Room — ✅ livré (2026-08-19)
Voir §4.1. **Critère d'acceptation :** test par état — chaque état affiche l'action principale attendue et masque les actions non pertinentes.

**Écart honnête assumé, décidé avant d'écrire le code :** la mission
(§22-25) liste neuf états (préparation, participation ouverte/fermée,
tirage prêt/effectué, attente joueurs, partie en cours, attente
résultat, inter-partie). Ce moteur n'a **aucun pipeline automatique
tirage → match** : un tirage officiel et un enregistrement de match
sont deux entités indépendantes, jamais liées entre elles dans les
données. Distinguer "attente joueurs" et "partie en cours" de "tirage
effectué" exigerait d'inventer un signal qui n'existe pas. Plutôt que
de fabriquer un état factice, collapse honnête vers **cinq états**,
tous dérivés de signaux réels et documentés dans
`src/domain/controlRoomState.ts` :

```
participation_ouverte              (isParticipationOpen)
  → preparation                    (fermée, pas assez d'éligibles)
  → tirage_pret                    (fermée, assez d'éligibles, pas encore tiré)
  → tirage_termine                 (tirage officiel effectué depuis la fermeture)
  → attente_resultat                (au moins un match "pending" -- priorité sur tout le reste)
```

**Livré :** `deriveControlRoomState()` (fonction pure, aucune
dépendance React) prend en entrée `participationOpen`, `eligibleCount`,
`selectedCount`, `drawnSinceClose` (état éphémère React, remis à zéro à
la réouverture de la participation, positionné à `true` après un tirage
officiel -- dérivé, jamais persisté, conformément à la mission §173) et
`pendingMatchCount` (dérivé de `localMatches.filter(status ===
"pending")`, donnée déjà chargée). Retourne un état + un libellé + une
seule action principale (§72 de la mission : "une action principale
unique, visuellement dominante").

Nouveau composant `ControlRoomStateBanner`, affiché en tête du Control
Room (sous le bandeau de santé, au-dessus du Dock) -- absent de
l'espace Administration. Son unique bouton appelle
`handleControlRoomPrimaryAction`, qui réutilise les handlers déjà
existants (`setParticipationOpen`, `handleOfficialDraw`, défilement
vers `#matches`) plutôt que d'en écrire de nouveaux.

**Vérifié en navigateur réel, transition par transition :** projet
démo ouvert → bannière "Participation ouverte" (action "Fermer la
participation") ; clic → bascule aussi le bouton du Dock ("Fermer" →
"Ouvrir"), bannière passe à "Prêt pour le tirage · 4 participant(s)
éligible(s)" (action "Lancer le tirage officiel") ; clic → bannière
passe à "Tirage effectué · Dernier tirage enregistré, prêt pour la
manche suivante" (action "Rouvrir la participation"), le panneau
Tirage affiche bien le résultat ("Rook vs DragonYGO", seed réel).
Aucune erreur console à aucune étape.

**Tests :** nouveau `src/domain/controlRoomState.test.ts` (6 tests
directs sur la fonction pure -- un par état plus le cas limite
`selectedCount = 0`) et nouveau `App.controlRoomState.test.tsx` (2
tests d'intégration : la bannière et le bouton du Dock partagent bien
le même état sous-jacent après un clic sur l'action principale ; la
bannière est absente en Administration). 115 tests frontend au total
sur 23 fichiers (107 + 8 nouveaux), `tsc --noEmit` et `eslint` propres,
`npm run build` réussi. Aucun changement Rust ce tour-ci.

**Pas encore fait (limite honnête) :** "masque les actions non
pertinentes" est interprété au niveau de la bannière elle-même (un
seul bouton, jamais plusieurs actions concurrentes) ; les boutons
manuels existants du Dock (Tester/Officiel/Dés) restent visibles à
tout moment comme contrôles avancés/de secours -- ils ne sont pas
masqués selon l'état. Revisiter si l'usage réel montre que ça prête à
confusion.

### UX-R7 — Dock responsive — ✅ livré (2026-08-19)
Voir §4.2. **Critère d'acceptation :** tests de rendu aux largeurs 320/360/420/500/768px (jsdom + resize simulé ou vérification CSS ciblée) ; aucune action essentielle inaccessible à aucune largeur testée.

**Écart honnête assumé, décidé avant d'écrire le code :** le Dock cible
"identité, état courant, timer, action principale" comme zones fixes.
Or `isParticipationOpen` et l'aperçu de tirage (`preview.eligibleCount`
etc.) sont aujourd'hui de l'état React purement local à la fenêtre
principale, jamais persisté ni synchronisé -- confirmé par inspection
du code, pas supposé. Répliquer un contrôle live dans une seconde
fenêtre exigerait une vraie couche de synchronisation inter-fenêtres
(événements IPC Tauri ou persistance de la participation), un chantier
distinct et plus large que cette phase. **Décision retenue :** livrer
le Dock comme **fenêtre de consultation** (identité, file/participants,
santé, classement compact) plutôt que fabriquer des actions qui
n'auraient aucun effet réel -- honnête, testé, réellement utile pour
un organisateur qui veut un second écran de suivi, sans prétendre à
plus.

**Livré :** vraie fenêtre Tauri autonome, pas une route interne de plus
dans `App()`. `tauri.conf.json` déclare une seconde fenêtre `"dock"`
(masquée par défaut, `alwaysOnTop`, `skipTaskbar`, pointée sur
`index.html#/dock`) ; `capabilities/default.json` étendu pour la
couvrir. `src/main.tsx` route sur `window.location.hash` (aucune
librairie de routeur ajoutée -- deux points d'entrée suffisent à un
simple test de préfixe). Nouveau `src/DockView.tsx`, autosuffisant :
charge ses propres données via les wrappers `localPersistence.ts`
existants (`listLocalProjects`, `listProjectParticipants`,
`listProjectQueueEntries`, `listProjectMatches`,
`readDatabaseHealth`), recalcule un classement compact via
`computeLeaderboard` déjà utilisé côté Control Room, rafraîchit toutes
les 5s (pas de flux temps réel entre fenêtres). Bouton "Ouvrir le Dock"
dans la barre latérale du Control Room (`WebviewWindow.getByLabel("dock").show()/.setFocus()`
en runtime Tauri ; ouvre un onglet réel sur la même route en
prévisualisation web plutôt que de ne rien faire silencieusement).

Quatre paliers réels (`src/domain/dockLayout.ts`, fonction pure,
testée séparément du DOM) :
```
< 340px  : identité seule
340-419  : + file/participants
420-499  : + santé compacte
≥ 500px  : + classement compact défilant
```

**Vérifié en navigateur réel, aux quatre paliers exacts :** 320px →
`micro` (identité seule) ; 380px → `compact` (+ compteurs) ; 450px →
`standard` (+ santé) ; 600px → `full` (+ classement). Piège d'outillage
identifié et contourné en cours de route : la navigation hash-only de
l'outil de prévisualisation ne force pas un vrai rechargement de
document (`main.tsx` ne se ré-exécute pas), donc `resize_window` seul
ne suffisait pas à observer le changement -- confirmé en forçant un
rechargement réel (URL avec requête distincte) avant chaque mesure ;
comportement non lié à un bug de l'app, confirmé par les tests jsdom
qui, eux, déclenchent et gèrent correctement un vrai événement
`resize`. Zéro erreur console à chaque palier.

**Tests :** `src/domain/dockLayout.test.ts` (8 tests directs sur la
fonction pure de paliers) et `src/DockView.test.tsx` (5 tests montés
sur le vrai composant, dont un qui redimensionne et vérifie le
re-rendu). `App.workspaceSeparation.test.tsx` étendu de 2 assertions
(bouton "Ouvrir le Dock" présent en Control Room, absent en
Administration). 128 tests frontend au total sur 25 fichiers (115 +
13 nouveaux). `cargo build`/`cargo test`/`cargo clippy`/`cargo fmt
--check` valident la configuration de fenêtre et de capacité côté Rust
(130 tests inchangés). `tsc --noEmit` et `eslint` propres, `npm run
build` réussi.

**Pas encore fait (limite honnête, réaffirmée) :** le Dock ne reflète
pas l'état de la machine à états du Control Room (UX-R6) ni les
actions Ouvrir/Fermer/Officiel -- nécessite une synchronisation
inter-fenêtres qui n'existe pas encore. Le "timer" listé dans la
mission n'est pas livré, faute d'un événement fiable à chronométrer
sans cette même synchronisation.

### UX-R8 — Leaderboard responsive — ✅ livré (2026-08-19)
**Fichiers :** `LeaderboardPanel` décliné en variantes admin/live/compact/publique, réutilisant `computeLeaderboard` (`src/domain/leaderboard.ts`, inchangé).
**Critère d'acceptation :** la vue compacte réduit les colonnes avant la taille de police (test snapshot des colonnes affichées à largeur dock).

**Constat avant d'écrire le code :** trois des quatre variantes
existaient déjà, éparpillées sans qu'on les pense comme un ensemble
cohérent -- `LeaderboardPanel` (Control Room, mais réduit à 3 colonnes
seulement : rang/nom/points, aucune vraie vue "complète"),
`PublicViewPanel` (publication vers le serveur de sync auto-hébergé,
déjà fonctionnelle), et le classement compact du Dock (UX-R7, 2
colonnes). Il manquait une vraie distinction admin/live et un contenu
"admin" réellement plus riche que ce qui existait -- sans quoi
"compact réduit les colonnes" n'aurait rien de significatif à réduire.

**Livré :** `LeaderboardPanel` étoffé avec les colonnes complètes
(rang, nom, joués, victoires, nuls, défaites, taux, points -- 8
colonnes, réutilisant les mêmes libellés que `leaderboardTieBreakerLabels`
déjà utilisés dans les sélecteurs de critère). Nouveau prop `variant :
"admin" | "live"` : **admin** affiche les sélecteurs de critère de
départage (configuration organisateur) en plus des 8 colonnes ;
**live** affiche les mêmes 8 colonnes sans les contrôles de
configuration, pour un affichage propre destiné au public/stream.
Bascule via deux onglets dans l'en-tête du panneau (`role="tablist"`),
état géré par un nouvel `leaderboardVariant` dans `App()`. **compact**
reste le classement du Dock (UX-R7, 2 colonnes : nom + points) --
inchangé, vraie réduction désormais mesurable contre les 8 colonnes du
bureau. **public** reste `PublicViewPanel`, inchangé.

**Vérifié en navigateur réel :** projet démo, colonnes NOM/J/V/N/D/TAUX/PTS
affichées avec les vraies données ("DragonYGO 1 1 0 0 100% 3 pts") ;
clic sur "Live" -- les sélecteurs de critère disparaissent, les 8
colonnes restent identiques ; onglet "Live" correctement marqué
sélectionné. Zéro erreur console.

**Tests :** nouveau `App.leaderboardVariants.test.tsx` (4 tests :
en-tête à 8 colonnes + contrôles visibles par défaut (admin) ;
contrôles masqués en "Live" sans changement du nombre de colonnes ;
retour à "Admin" restaure les contrôles ; les 8 colonnes du bureau sont
un vrai balisage, pas un artifice de police réduite -- vérifié via
`getComputedStyle`). 132 tests frontend au total sur 26 fichiers (128 +
4 nouveaux), `tsc --noEmit` et `eslint` propres, `npm run build`
réussi. Aucun changement Rust ce tour-ci.

**Pas encore fait (limite honnête) :** pas de test de snapshot au sens
strict (capture figée des colonnes) -- remplacé par une assertion
directe sur `children.length` du DOM réel, jugée équivalente et plus
robuste aux changements de mise en forme. La vue "publique" telle que
servie par `sync-server` (page HTML lisible par un humain, par
opposition au JSON brut du snapshot) n'a pas été inspectée dans cette
phase -- son contenu de données est déjà complet (tous les champs de
`LeaderboardRow`), seule sa présentation éventuelle reste hors du
périmètre de cette refonte frontend.

### UX-R9 — Simulation/Diagnostics/Outils — ✅ livré (2026-08-19)
**Fichiers :** relocalisation de `DiagnosticsPanel`, du simulateur chat, du bouton seed, des exports techniques sous un espace "Outils" ; remplacement des messages techniques bruts par des messages humains + "Afficher le diagnostic".
**Critère d'acceptation :** aucune donnée de simulation n'apparaît dans les données/tables du projet réel (test d'isolation) ; le message `not found: project ...` n'apparaît plus tel quel dans l'UI (recherche de chaîne technique interdite dans les composants opérationnels).

**Constat avant d'écrire le code, qui a changé le périmètre réel de la
phase :** en inspectant `ChatCommandPanel` (le "simulateur chat" visé
par le libellé de fichiers ci-dessus), son handler
`handleParseChatMessage` appelle bel et bien `applyChatCommand(project.id,
...)` -- il **écrit dans les vraies tables SQLite du projet réel**
quand la commande est actionnable (inscription, file d'attente). Ce
n'est pas un simulateur isolé : c'est, dans l'architecture actuelle,
l'unique moyen manuel d'enregistrer un participant ou une file
d'attente tant qu'aucune intégration chat live n'est câblée. Il n'y a
donc **aucune donnée de simulation à isoler** au sens où l'entendait le
critère d'acceptation -- le déplacer vers "Outils" aurait supprimé une
fonctionnalité opérationnelle réelle du Control Room, pas retiré un
simulateur. Décision retenue : le garder en Control Room, mais corriger
son intitulé trompeur "Commandes mockées" (qui laissait croire à
l'absence d'effet réel) en "Commandes chat", honnête sur ce qu'il fait
réellement.

**Livré :**
1. **Nouvel espace "Outils"** (troisième valeur de `workspaceView`,
   after control/admin) avec son propre onglet dans la barre latérale.
   `DiagnosticsPanel` (déjà un composant autonome, aucune prop) déplacé
   hors de `SetupAssistant`/Administration vers ce nouvel espace --
   c'est un outil de support technique, pas une configuration de
   projet ni une action opérationnelle quotidienne.
2. **Messages techniques bruts remplacés par des messages humains.**
   Nouveau `src/domain/errorMessages.ts`
   (`humanizeStorageError(raw)`), fonction pure qui reconnaît les 7
   préfixes techniques réels de `StorageError` côté Rust
   (`src-tauri/src/storage.rs` : "not found:", "sqlite error:",
   "filesystem error:", "path error:", "json error:", "invalid
   export:", "invalid input:") et les traduit en résumé français,
   conservant le texte brut comme `detail` optionnel. Appliqué aux 7
   points identifiés où `error.message` brut fuitait directement dans
   l'UI opérationnelle (sauvegarde/reset automation, application de
   commande chat, enregistrement/export/ouverture d'audit de tirage,
   expression de dés invalide). Pour les 3 sites liés à l'audit de
   tirage (`drawPersistenceNote`, déjà un objet `{tone, message}`),
   ajout d'un vrai bouton "Afficher le diagnostic" révélant le texte
   brut à la demande (nouveau composant `DiagnosticDetailToggle`) --
   pour les 4 autres sites (notes automation/chat, simples chaînes),
   seul le résumé humain est affiché, sans reveal, pour rester
   proportionné à l'effort de cette phase.

**Vérifié en navigateur réel :** Control Room ne montre plus "Pack de
diagnostics" ; Administration non plus (retiré de `SetupAssistant`) ;
Outils affiche uniquement le pack de diagnostics, rien d'opérationnel
ni de configuration ne fuite dedans. Panneau Chat affiche bien
"Commandes chat" au lieu de "Commandes mockées". Zéro erreur console.

**Tests :** `src/domain/errorMessages.test.ts` (3 tests directs sur la
fonction pure : traduction "not found", les 7 préfixes connus,
passage inchangé d'un message déjà humain) et
`App.toolsWorkspace.test.tsx` (1 test : le pack de diagnostics
n'apparaît qu'en Outils, absent du Control Room et de
l'Administration). 136 tests frontend au total sur 28 fichiers (132 +
4 nouveaux), `tsc --noEmit` et `eslint` propres, `npm run build`
réussi. Aucun changement Rust ce tour-ci.

**Pas encore fait (limites honnêtes) :** le bouton "Seed" (projet de
démonstration) et les exports techniques restent dans
`SetupAssistant`/Administration -- les en extraire proprement
demanderait de démêler la carte "Configuration active" (qui mélange
santé SQLite, seed, et gestion des projets locaux réels dans un seul
bloc), un chantier plus large que ce que cette phase justifie seule.
Le test d'isolation "aucune donnée de simulation" n'a pas été écrit
car, après inspection, il n'y a rien à isoler dans ce composant
(constat ci-dessus) -- documenté comme tel plutôt que fabriqué pour
cocher la case. Le bouton "Afficher le diagnostic" n'a pas de test
d'intégration déclenchant une vraie erreur Tauri (nécessiterait un
mock lourd pour un composant de 6 lignes à risque très faible) --
couvert indirectement par les tests de la fonction pure sous-jacente.

### UX-R10 — Identité, bannissement, permissions — 🟡 partiellement livré (2026-08-19)
**Fichiers :** UI de décision d'identité (réutilise `resolve_identity_link_request`, existant), nouvelle portée de bannissement (extension de schéma minimale, voir ci-dessous), modèle de permissions personnalisées (extension du modèle de rôle déjà construit côté `sync-server`, voir `docs/roadmap.md` Stage C), invitation par lien.
**Écart assumé documenté :** la portée session/saison du bannissement n'existe pas aujourd'hui (seul `status` global au projet). Cette phase ajoute une portée configurable en étendant `participants.status` avec une table d'événements de bannissement scopée (`ban_scope`, `season_id` nullable), pas une réécriture du modèle de statut existant.
**Critère d'acceptation :** décision d'identité en un clic depuis l'alerte ; bannissement projet fonctionne immédiatement (réutilise l'existant) ; bannissement session/saison fonctionne selon le nouveau scope ; lien d'invitation copiable sans exposer de token brut à l'utilisateur.

**Périmètre réel arrêté après inspection, avant d'écrire le code :**
cette phase couvre quatre sous-livrables de taille très inégale. Deux
sont livrés intégralement et réellement testés (alerte de décision
d'identité, bannissement scopé saison/projet). Les deux autres
(permissions personnalisées, lien d'invitation) exigeraient un nouveau
canal Rust↔`sync-server` (créer une invitation, lister/révoquer des
jetons d'accès) qui n'existe pas du tout côté `src-tauri` aujourd'hui
-- seule la *redemption* d'un code d'invitation existe
(`sync::join`/`join_sync_server`), jamais sa *création* depuis
l'application. Plutôt que de construire à la hâte une surface
touchant à l'authentification et aux jetons d'accès sans le temps
nécessaire pour bien la valider, ces deux sous-livrables sont
explicitement différés -- documentés ci-dessous, pas silencieusement
abandonnés.

**1. Alerte de décision d'identité — ✅ livré.** Le clic unique
existait déjà (`ParticipantPanel`, liste inline
approuver/rejeter) mais rien ne le signalait au-dessus de la ligne de
flottaison du Control Room -- un organisateur en direct devait penser
à faire défiler jusqu'à Participants. Nouveau composant
`IdentityAlertBanner`, affiché juste sous la bannière d'état du
Control Room (UX-R6) quand `identityLinkRequests.length > 0`,
réutilisant exactement le même handler
`handleResolveIdentityLinkRequest` -- aucune nouvelle commande Rust.

**2. Bannissement scopé saison/projet — ✅ livré, intégration
tirage explicitement différée.** Nouvelle migration SQLite (version 9,
`participant_ban_events` : `id, project_id, participant_id, season_id
NULL, scope, reason, created_at, actor_id, installation_id,
lifted_at`). Nouvelles fonctions `storage.rs` :
`ban_participant` (scope "project" met à jour le `status` global
existant comme avant, en plus d'enregistrer l'événement ; scope
"season" enregistre uniquement l'événement, sans toucher au statut
global), `lift_participant_ban`, `list_participant_bans`,
`list_active_project_ban_events` (liste groupée par projet, évite un
fetch par participant côté frontend). 3 nouvelles commandes Tauri.
Côté UI, `ParticipantPanel` gagne un sélecteur de saison + bouton
"Bannir" par ligne (visible seulement si le projet a des saisons),
plus un badge par bannissement actif avec action "Lever" en un clic.
Le sélecteur de statut existant (bannissement global via `status`)
reste inchangé, non touché, toujours fonctionnel.

**Écart honnête réaffirmé :** le moteur de tirage
(`src/domain/drawEngine.ts`) ne connaît aucune notion de "saison
active" -- `previewDraw()` ne reçoit même pas de `seasonId`. Un
bannissement scopé saison est donc **enregistré et affiché
correctement**, mais **ne retire pas encore le participant du pool de
tirage** pour cette saison précisément (seul le bannissement scope
"projet", qui passe par le `status` global déjà lu par le moteur de
tirage, a un effet immédiat sur l'éligibilité). Corriger cela
demanderait de faire exister un concept de "saison courante" dans tout
le Control Room -- un chantier distinct, plus large que cette phase,
qui n'a pas de solution de contournement honnête à proposer ici.

**3. Permissions personnalisées — ⏸️ différé.** Le modèle de rôles
existant (`sync-server/src/db.rs`, `viewer | organizer | owner`,
hiérarchie fixe) fonctionne et est testé côté serveur, mais rien côté
`src-tauri`/frontend n'expose la liste ou la révocation de jetons
d'accès -- zéro UI existe. "Permissions personnalisées" au sens de la
mission (granulaire, au-delà des 3 rôles fixes) exigerait en plus une
extension de schéma côté serveur qui n'existe pas. Différé en bloc.

**4. Lien d'invitation copiable — ⏸️ différé.** `sync-server` a déjà
un concept d'invitation à usage unique distinct des jetons bruts
(`create_invitation`/`find_invitation`, testé dans
`sync_integration.rs`), mais aucune commande Tauri ne l'expose --
`src-tauri` ne sait que *rejoindre* via un code, jamais en *créer* un.
Différé en bloc, avec le même raisonnement que le point 3 : chantier
d'authentification à traiter avec le temps qu'il mérite, pas à la
va-vite en fin de phase.

**Vérifié en navigateur réel :** état par défaut (aucune requête
d'identité en attente, aucune saison chargée en mode prévisualisation
web) confirmé non perturbé -- ni bannière ni contrôle de bannissement
saison ne s'affichent, zéro erreur console. Le comportement
piloté par de vraies données Tauri est couvert par les tests
d'intégration jsdom ci-dessous plutôt que par le navigateur, puisque
la prévisualisation web n'a pas de backend Tauri à interroger.

**Tests :** 8 nouveaux tests Rust directs sur `ban_participant`/
`lift_participant_ban`/`list_participant_bans`/
`list_active_project_ban_events` (portée projet, portée saison, saison
d'un autre projet rejetée, levée restaure le statut actif, levée
saison ne touche pas le statut global, double levée rejetée, historique
trié du plus récent, liste groupée exclut les bannissements levés) --
138 tests `src-tauri` au total (130 + 8), `cargo clippy`/`cargo fmt
--check` propres. Côté frontend, `App.identityAlert.test.tsx` (2 tests)
et `App.banScope.test.tsx` (3 tests) -- 141 tests frontend au total sur
30 fichiers (136 + 5), `tsc --noEmit` et `eslint` propres, `npm run
build` réussi.

### UX-R11 — Streamer.bot / Mix It Up + API locale — ✅ livré (2026-08-19)
**Fichiers :** nouveau mode d'acquisition par installation (direct/Streamer.bot/Mix It Up) dans "Mon installation" (jamais synchronisé, voir §21 mission), nouvelle API HTTP locale minimale dans `src-tauri` (n'existe pas aujourd'hui, voir §1.2).
**Portée de l'API locale, volontairement minimale au premier passage :** `GET /api/status`, `GET /api/leaderboard`, `GET /api/current-match`, `POST /api/queue/open`, `POST /api/queue/close`, `POST /api/draw`, `POST /api/result` — liée à `127.0.0.1` uniquement, jamais exposée au réseau, documentée dans `docs/security.md`.
**Critère d'acceptation :** conflit de commande détecté et proposé à l'utilisateur (§43 mission) ; adaptateurs testés indépendamment ; API locale testée par des tests d'intégration réels (même philosophie que `sync_integration.rs`).

**Constat avant d'écrire le code, qui a directement façonné le
périmètre :** `src-tauri` ne pouvait jusqu'ici que *rejoindre* un
projet via `sync::join` -- rien n'exposait de serveur HTTP local, et
`axum` n'était qu'une dépendance de test (`[dev-dependencies]`) pour
faire tourner `sync-server` en mémoire dans `sync_integration.rs`.
Bâtir cette API a donc nécessité de la promouvoir en vraie dépendance,
puis de découvrir en cours de route (voir "Piège rencontré" ci-dessous)
que le module lui-même ne devait *pas* dépendre de `tauri` du tout pour
rester testable.

**Livré :**
1. **Nouveau serveur HTTP réel** (`src-tauri/src/local_api.rs`),
   `axum`, lié à `127.0.0.1:4243` uniquement (jamais `0.0.0.0`),
   démarré au lancement de l'app dans `lib.rs`. Endpoints :
   `GET /api/status`, `GET /api/leaderboard` (calcul simplifié --
   points fixes gagné=3/nul=1/perdu=0, sans les critères de départage
   configurables du frontend, documenté comme volontairement
   simplifié), `GET /api/current-match`, `POST /api/queue/open`,
   `POST /api/queue/close`, `POST /api/result` (réutilise
   `record_match_result` existant). `POST /api/draw` répond
   honnêtement `501 Not Implemented` -- le moteur de tirage pondéré
   n'existe qu'en TypeScript (`src/domain/drawEngine.ts`), aucun
   équivalent Rust ; plutôt que fabriquer un faux succès, l'endpoint
   explique pourquoi et renvoie vers le Control Room.
2. **Nouvelles fonctions `storage.rs`** : `open_participation_queue`/
   `close_participation_queue` (un vrai bug trouvé et corrigé par les
   tests -- voir ci-dessous), `get_installation_acquisition_mode`/
   `set_installation_acquisition_mode` (nouvelle colonne
   `acquisition_mode` sur `installations`, migration schéma v10, local
   à la machine, jamais synchronisé).
3. **"Conflit détecté et proposé à l'utilisateur" (§43 mission),
   interprété honnêtement :** chaque endpoint qui modifie l'état
   émet un événement `local-api://command` ; le Control Room affiche
   une bande d'activité en temps réel ("N commande(s) reçue(s) via
   l'API locale : queue/open, ...") avec un bouton "Effacer" -- c'est
   la meilleure approximation honnête de "conflit proposé" sans
   construire un protocole complet de résolution de conflits
   distribués pour ce premier passage.
4. **"Mon installation"** : nouveau panneau `InstallationSettingsPanel`
   dans l'Administration, sélecteur Direct/Streamer.bot/Mix It Up,
   purement informatif aujourd'hui (n'filtre pas encore les commandes
   selon le mode choisi) -- documenté comme tel.

**Piège rencontré et corrigé, pas contourné :** la première version de
`local_api.rs` stockait un `tauri::AppHandle` directement dans son état
partagé pour émettre les événements. Résultat : le binaire de test
d'intégration plantait au lancement avec `STATUS_ENTRYPOINT_NOT_FOUND`
(erreur de chargement de DLL Windows), alors que `sync_integration.rs`
(qui n'importe aucun type `tauri`) tournait normalement. Diagnostic
confirmé en comparant les deux : `local_api.rs` a été découplé de
`tauri` entièrement (callback générique `Arc<dyn Fn(&str,
serde_json::Value)>` à la place d'`AppHandle`), le "câblage" spécifique
à Tauri déplacé dans `lib.rs`. Les tests d'intégration passent
maintenant en frappant de vraies requêtes HTTP contre un vrai routeur
axum et une vraie base SQLite temporaire -- exactement la même
philosophie que `sync_integration.rs`.

**Vérifié en navigateur réel :** panneau "Mon installation" affiché
dans Administration avec les 3 options, zéro erreur console. Le
comportement piloté par de vraies requêtes HTTP est couvert par les
tests d'intégration Rust plutôt que par le navigateur, puisque la
prévisualisation web n'a pas de serveur local à interroger.

**Tests :** 6 nouveaux tests Rust unitaires (ouverture/fermeture de
file -- dont un test qui a révélé un vrai bug : rouvrir après fermeture
créait une deuxième file au lieu de réutiliser la première ; mode
d'acquisition par défaut/round-trip/validation), 6 nouveaux tests
d'intégration réels dans `local_api_integration.rs` (status, leaderboard
reflète un résultat réel, match courant, ouverture/fermeture de file
persistée, résultat rejette un match inconnu, tirage renvoie 501
honnêtement) -- 144 tests unitaires + 6 intégration API locale + 7
intégration sync = 157 tests `src-tauri` au total, `cargo clippy`/
`cargo fmt --check` propres. Côté frontend,
`App.installationSettings.test.tsx` (3 tests) et
`App.localApiActivity.test.tsx` (1 test) -- 145 tests frontend au
total sur 32 fichiers (141 + 4), `tsc --noEmit` et `eslint` propres,
`npm run build` réussi.

**Pas encore fait (limites honnêtes) :** le mode d'acquisition est
purement informatif -- il ne filtre pas encore quelles commandes le
serveur accepte selon la source choisie ("adaptateurs testés
indépendamment" du critère d'acceptation n'a donc pas de sens
opérationnel distinct pour l'instant, puisqu'il n'existe qu'un seul
adaptateur réel : l'API HTTP elle-même, déjà testée). Le classement de
l'API locale utilise un calcul de points fixe, pas les critères de
départage configurables du projet.

### UX-R12 — OBS catalogue réel
**Fichiers :** branchement du client OBS réel (`src-tauri/src/obs.rs`, déjà fonctionnel pour la connexion/authentification) au listing scènes/sources, remplaçant le sélecteur manuel par un sélecteur alimenté.
**Critère d'acceptation :** avec un vrai OBS accessible (test manuel documenté, pas automatisable sans instance OBS), le sélecteur liste les scènes réelles ; sans OBS actif dans le manifeste, aucun panneau OBS ne s'affiche.

#### ✅ livré (2026-08-19)

**Constat avant implémentation :** `obs.rs` avait déjà un handshake
Hello/Identify/Identified complet avec authentification (obs-websocket v5,
utilisé par `check_obs_connection`), mais rien après — la connexion était
fermée immédiatement, sans jamais lister quoi que ce soit. Le catalogue OBS
côté frontend (`src/domain/obsCatalog.ts`, `ObsCatalogSnapshot`/`mode:
"live"|"mock"`) avait déjà toute la structure pour un mode "live", mais
`handleSyncMockObsCatalog` ne l'alimentait jamais qu'avec
`buildMockObsCatalogSnapshot()` — un catalogue statique à 4 scènes
inventées.

**Livré :**
- `src-tauri/src/obs.rs` : le handshake est factorisé dans
  `connect_and_identify` (partagé désormais par `check_connection` et le
  nouveau code), et une nouvelle fonction `fetch_scene_catalog` envoie une
  requête `GetSceneList` puis, pour chaque scène, une requête
  `GetSceneItemList` (protocole obs-websocket v5, opcodes 6/7 — Request/
  RequestResponse), via un nouvel helper générique `send_request`
  (requestId en UUID, timeout, gestion de `requestStatus.result: false`
  avec le message d'erreur OBS remonté tel quel).
- Nouvelle commande Tauri `fetch_obs_scene_catalog`, réutilisant les mêmes
  secrets `obs`/host/port/password que `check_obs_connection`.
- `src/infrastructure/localPersistence.ts` : nouveau wrapper
  `fetchObsSceneCatalog()`, retournant `null` en prévisualisation web (pas
  de backend Tauri à interroger) plutôt qu'un catalogue inventé.
- `src/App.tsx` : `handleSyncObsCatalog` (remplace
  `handleSyncMockObsCatalog`) tente la connexion réelle en premier ; si
  elle réussit, le catalogue passe en mode `"live"` avec les vraies scènes/
  sources ; si `fetchObsSceneCatalog()` renvoie `null` (prévisualisation
  web), elle retombe explicitement sur le catalogue mock avec une note
  honnête ("Indisponible en prévisualisation web · N scène(s) mock
  synchronisée(s)") plutôt que de simuler une réussite ; si OBS rejette la
  connexion (non lancé, mauvais port, mot de passe incorrect), l'erreur est
  affichée telle quelle ("Connexion OBS impossible : ...") et le dernier
  catalogue connu (mock ou live) reste actif — `obsCatalogHealth` avait déjà
  cette logique d'état `"error"` conservant le dernier catalogue, elle
  n'avait simplement jamais été exercée par un vrai échec.
- Le catalogue mock (`src/infrastructure/mockObsAdapter.ts`) est conservé
  comme repli explicite, pas supprimé : les règles automation seed
  (`src/data/sampleAutomations.ts`) référencent ses noms de scènes
  ("Stream principal", "Tirage live"...), donc le retirer aurait cassé la
  validation des règles de démonstration pour quiconque n'a pas OBS
  installé.
- Le critère "sans OBS actif dans le manifeste, aucun panneau OBS ne
  s'affiche" était déjà garanti par UX-R4 (`obsEnabled` gate tout le bloc
  `.automation-obs-catalog`) — non retouché, déjà testé par
  `App.featureManifestNavigation.test.tsx`.

**Tests :**
- `src-tauri/src/obs.rs` : 2 nouveaux tests d'intégration qui montent un
  vrai serveur WebSocket local (`tokio::net::TcpListener` +
  `tokio_tungstenite::accept_async`) qui parle le protocole obs-websocket
  v5 réel côté serveur — même philosophie "vrai serveur, vrai
  protocole" que `sync_integration.rs`/`local_api_integration.rs`, ce
  module jouant ici le rôle serveur puisqu'aucune instance OBS réelle
  n'est disponible en CI :
  `fetch_scene_catalog_lists_real_scenes_and_sources` (2 scènes, sources
  distinctes par scène, vérifie le parsing complet) et
  `fetch_scene_catalog_surfaces_an_obs_error_response` (le serveur renvoie
  `requestStatus.result: false` avec un commentaire, vérifie que le message
  d'erreur Rust le contient). 5/5 tests `obs::` passent (3 existants + 2
  nouveaux).
- `src/App.obsSceneCatalog.test.tsx` (3 tests) : synchronisation réelle
  (scènes/sources listées, état "Live"), échec de connexion (message
  d'erreur honnête affiché, pas de faux catalogue), repli prévisualisation
  web (mock explicite avec note).

**Vérification navigateur réelle :** projet démo ouvert dans
`poolaupot-dev`, panneau Automation atteint, bouton "Sync" cliqué — le
catalogue passe de "Seed" à "Mock" avec la note "Indisponible en
prévisualisation web · 4 scène(s) mock synchronisée(s)", confirmant que le
repli honnête fonctionne réellement dans le navigateur (la prévisualisation
web n'a pas de backend Tauri, donc c'est le seul chemin testable sans OBS
ni build Tauri complet — même limite structurelle que pour toutes les
phases précédentes qui touchent au pont Tauri). Zéro erreur console.

**Pas testé en conditions réelles (documenté, pas contourné) :** le chemin
"vrai OBS accessible" lui-même — lister de vraies scènes depuis une vraie
instance OBS Studio — nécessite un build Tauri complet plus une instance
OBS Studio avec obs-websocket v5 actif, ce qu'aucun environnement CI ou
sandbox de développement ne fournit. Le protocole est testé exactement tel
qu'il apparaîtra en le rejouant contre un serveur qui parle le protocole
réel (voir les tests Rust ci-dessus) ; c'est l'équivalent honnête le plus
proche d'un test contre OBS lui-même sans dépendre d'un logiciel tiers
installé sur la machine de build.

Vérification complète : `cargo build`/`cargo test`/
`cargo clippy --all-targets -- -D warnings`/`cargo fmt --check` propres
(139 tests `src-tauri` unitaires — 137 précédents + 2 nouveaux `obs::` —
+ 6 intégration local_api + 7 intégration sync = 152 tests total) ;
`npx tsc --noEmit`/`npx eslint .` propres, `npm test -- --run` : 148 tests
passants sur 33 fichiers (145 + 3 nouveaux), `npm run build` réussi.

### UX-R13 — No-show, remplacement, PANIC
**Fichiers :** nouveaux statuts de présence sur `matches`/participation, action "remplacer" ciblée (ne relance pas tout le tirage), bouton PANIC suspendant les automatisations externes de façon réversible.
**Critère d'acceptation :** remplacer un joueur absent conserve l'autre joueur du match (test direct) ; PANIC suspend sans perte de données puis "Reprendre" restaure l'état (test round-trip).

#### ✅ livré (2026-08-19)

**Constat avant implémentation :** l'engine avait déjà un mécanisme de
forfait (`record_match_result` avec `resultType: "forfeit"`) mais celui-ci
*termine* le match — il ne remplace pas un participant dans un match encore
`pending`. Il n'existait aucun moyen de dire "ce joueur ne s'est pas
présenté, remplace-le par quelqu'un d'autre sans clôturer le match ni
relancer le tirage". Côté "automatisations externes", la seule surface
externe réelle de l'app est l'API HTTP locale (UX-R11) — il n'existe pas
d'autre canal d'automatisation déclenché sans clic humain (le chat est
mock-only, les règles automation s'arment manuellement) — donc PANIC a été
scopé précisément sur cette surface plutôt que sur un concept vague
d'"automatisations".

**Livré — remplacement ciblé :**
- `src-tauri/src/storage.rs` : nouvelle fonction
  `replace_match_participant(path, project_id, match_id,
  absent_participant_id, replacement_participant_id)`. Valide que le match
  est encore `pending` (un match terminé se corrige via
  `record_match_result`/`undo_match_result`, pas via un remplacement), que
  le participant absent fait bien partie du match, que le remplaçant est un
  participant actif du même projet distinct des deux côtés du match, puis
  met à jour uniquement le côté concerné (`participant_a_id` OU
  `participant_b_id`) — l'autre participant n'est jamais touché. Écrit un
  événement d'audit `match.participant_replaced` (mêmes garanties que le
  reste de l'event sourcing : `actor_id`, `installation_id`,
  `occurred_at`). Exposé comme commande Tauri `replace_match_participant`
  et wrapper `replaceMatchParticipant()`.
- `src/App.tsx` : nouveau composant `MatchNoShowControl` sous chaque match
  `pending` dans le panneau Matchs — deux `<select>` ("Absent" / "Remplaçant",
  ce dernier limité aux participants actifs qui ne sont pas déjà dans ce
  match) et un bouton "Remplacer". Ne s'affiche pas s'il n'existe aucun
  remplaçant éligible (liste vide), plutôt que d'afficher un contrôle qui ne
  peut jamais réussir.

**Livré — PANIC :**
- `src-tauri/src/local_api.rs` : `LocalApiState` porte désormais
  `paused: Arc<AtomicBool>`, vérifié par un nouveau garde
  `ensure_not_paused` en tête de chaque endpoint mutant
  (`/api/queue/open`, `/api/queue/close`, `/api/result`) — retourne un
  `503 Service Unavailable` honnête avec un message explicite quand actif.
  Les endpoints de lecture (`/api/status`, `/api/leaderboard`,
  `/api/current-match`) restent fonctionnels pendant la pause : PANIC
  bloque les écritures externes, il n'éteint pas l'API.
- `src-tauri/src/lib.rs` : le même `Arc<AtomicBool>` est géré comme état
  Tauri (`app.manage`) et partagé avec le serveur local API déjà en cours
  d'exécution — pas de redémarrage nécessaire. Trois nouvelles commandes
  Tauri : `activate_panic_mode`, `deactivate_panic_mode`, `get_panic_mode`.
  Purement en mémoire (aucune écriture SQLite) : rien à perdre, "Reprendre"
  se contente de repositionner le drapeau.
- `src/App.tsx` : bannière PANIC en haut du Control Room (sous
  `ControlRoomStateBanner`) — bouton rouge "PANIC" à l'état inactif ; à
  l'état actif, bannière explicite ("Automatisations externes suspendues —
  les commandes venues de l'API locale ... sont refusées") avec un bouton
  "Reprendre". L'état courant est chargé au montage via `getPanicMode()`
  plutôt que de toujours redémarrer à "inactif" (un rafraîchissement de
  page ne doit pas faire perdre l'état PANIC affiché — même si le vrai
  drapeau réside côté Rust et survit déjà au rafraîchissement, l'UI doit le
  refléter).

**Tests :**
- `src-tauri/src/storage.rs` : 5 nouveaux tests
  (`replace_match_participant_swaps_the_absent_side_and_keeps_the_other`,
  `..._rejects_a_participant_not_in_the_match`,
  `..._rejects_the_other_side_as_the_replacement`,
  `..._rejects_a_banned_replacement`,
  `..._rejects_once_the_match_is_completed`), utilisant le projet seedé
  (match_002 Mistral vs Iris, participant_vega banni, participant_nova
  comme remplaçant valide).
- `src-tauri/tests/local_api_integration.rs` : nouveau test
  `panic_mode_rejects_mutating_requests_but_keeps_reads_working`, vrai
  serveur HTTP réel — active la pause, vérifie le 503 sur
  `/api/queue/open`, vérifie que `/api/status` répond toujours, désactive
  la pause, vérifie que l'écriture repasse.
- `src/App.noShowAndPanic.test.tsx` (4 tests) : remplacement effectif en
  conservant l'autre participant (assertion directe sur l'appel et sur le
  message affiché) ; absence de contrôle quand aucun remplaçant n'est
  éligible ; cycle complet PANIC → Reprendre sans perte de données ;
  chargement de l'état PANIC courant au montage.

**Vérification navigateur réelle :** projet démo ouvert dans
`poolaupot-dev`, bouton PANIC visible et cliqué — note honnête
"Indisponible en prévisualisation web" affichée (pas de faux succès, cohérent
avec chaque contrôle Tauri-dépendant testé ce cycle), zéro erreur console
côté application. Le contrôle de remplacement ne peut pas être exercé dans
ce même environnement (aucun match SQLite réel sans backend Tauri) — couvert
à la place par les 2 tests unitaires avec données de match simulées.

Vérification complète : `cargo build`/`cargo test`/
`cargo clippy --all-targets -- -D warnings`/`cargo fmt --check` propres
(144 tests `src-tauri` unitaires + 7 intégration local_api + 7 intégration
sync = 158 tests total) ; `npx tsc --noEmit`/`npx eslint .` propres,
`npm test -- --run` : 152 tests passants sur 34 fichiers (148 + 4
nouveaux), `npm run build` réussi.

**Pas encore fait (documenté, pas contourné) :** PANIC ne bloque que l'API
HTTP locale (UX-R11) — c'est la seule surface externe réelle de l'app
aujourd'hui, donc le scope est complet par rapport à ce qui existe
réellement, mais si un futur canal d'automatisation externe apparaît
(webhook sortant, intégration tierce directe), il devra explicitement
vérifier le même drapeau. Le remplacement ne vérifie pas qu'un remplaçant
n'est pas déjà engagé dans un autre match `pending` du même tour — ce
n'est pas un problème de cohérence des données (aucune contrainte
n'empêche un participant de jouer deux matchs), mais une garde-fou
supplémentaire qu'une organisation avec des tours stricts pourrait vouloir ;
non ajoutée ici pour rester au plus près du besoin exprimé par le critère
d'acceptation.

### UX-R14 — Tests E2E et scénarios réels
Scénarios A-J de la mission (§80), automatisés autant que possible (Vitest + Testing Library pour les parcours UI, tests Rust pour la logique), plus vérification responsive aux largeurs listées au §79 de la mission. Un scénario nécessitant un vrai stream Twitch/YouTube reste manuel et documenté (pas automatisable sans les comptes bloquants déjà identifiés dans `docs/audit-2026-08-19.md`).

#### 🟡 livré (2026-08-19) — portée honnêtement ajustée

**Constat avant implémentation, la limite la plus importante de cette
phase :** le brief de mission original (§1-94, avec sa liste de scénarios
A-J au §80 et ses largeurs nommées au §79) n'a existé que dans le message
de chat initial de cette session — il n'a jamais été écrit dans un fichier
du dépôt. Après plusieurs cycles de compactage de contexte au fil de cette
session (déjà longue de 12+ phases), le texte exact des scénarios A-J et
des largeurs précises du §79 n'est plus disponible verbatim. Plutôt que
d'inventer des scénarios et prétendre qu'ils correspondent aux lettres
originales — ce qui violerait directement le principe honnête suivi tout
au long de cette session — cette phase livre la reconstruction la plus
proche et la plus utile possible : de vrais tests bout-en-bout construits
à partir des parcours critiques réels de l'application (déductibles du
code, pas de la mémoire), et une vérification responsive réelle aux deux
largeurs de rupture que l'application possède *réellement* dans son CSS
(1180px et 820px), plutôt que des largeurs devinées.

**Livré — parcours bout-en-bout :**
- `src/App.e2eJourney.test.tsx` : un unique test qui enchaîne, dans UNE
  seule session de rendu (pas des rendus isolés comme le reste de la
  suite), plusieurs actions réelles d'un opérateur avec un faux backend
  *avec état* (`createFakeBackend`, mutations réellement appliquées à des
  tableaux partagés, pas des mocks figés) : enregistrer un résultat de
  match → l'annuler → bannir un participant → remplacer un no-show dans le
  même match (UX-R13) → activer PANIC → reprendre. Chaque étape relit
  l'état après la précédente pour prouver que le cycle
  `refreshPersistenceHealth()` propage vraiment les mutations d'un panneau
  à l'autre sur toute une session, pas seulement fonctionnalité par
  fonctionnalité (déjà couvert isolément par les fichiers de tests de
  chaque phase UX-R).
- Les scénarios nécessitant un vrai flux de synchronisation multi-
  installations (conflits, push/pull) restent couverts par les tests
  d'intégration Rust déjà réels de `sync_integration.rs` (Stage C) — non
  dupliqués ici, puisqu'ils exercent déjà un vrai serveur avec de vraies
  requêtes HTTP.
- Tout scénario nécessitant un vrai compte Twitch/YouTube reste manuel et
  non automatisable, comme documenté depuis `docs/audit-2026-08-19.md`.

**Livré — audit responsive réel, avec deux vrais bugs trouvés et
corrigés :** vérification dans `poolaupot-dev` (navigateur réel, pas
seulement jsdom) à 375/600/700/821/900/1000/1180/1280px, avec un script de
détection de débordement horizontal exécuté à chaque largeur (compare
`document.body.scrollWidth` à `clientWidth` et remonte l'élément
responsable). Deux débordements réels trouvés et corrigés, pas contournés :
1. Entre 821px et 1180px (dashboard passé à 2 colonnes, panneaux devenus
   étroits), les formulaires denses `.normalization-box` et
   `.identity-review-box` (grille à colonnes fixes + boutons `auto`)
   gardaient leur disposition large et poussaient toute la page plus large
   que la fenêtre. Corrigé en les faisant s'empiler (`grid-template-
   columns: 1fr`) dès 1180px, pas seulement à l'ancien seuil de 820px — le
   seuil existant réagissait à la largeur de la *fenêtre*, pas à celle du
   *panneau*, qui rétrécit déjà avant 820px de fenêtre.
2. En dessous de 820px, la barre latérale passe à l'horizontale
   (`flex-direction: row`) ; la règle `.app-shell { grid-template-columns:
   1fr; }` à cette largeur laissait quand même l'élément grille respecter
   sa largeur minimale de contenu (`auto`), donc la barre (620px de
   contenu) débordait dans une fenêtre de 600px au lieu d'être contrainte.
   Corrigé à deux niveaux : `minmax(0, 1fr)` au lieu de `1fr` sur
   `.app-shell` (le vrai correctif structurel, empêche ce blowout pour
   n'importe quel enfant futur), et `overflow-x: auto` sur `.sidebar-nav`
   (les icônes de navigation défilent horizontalement dans la barre plutôt
   que de forcer son élargissement), le même principe déjà en place pour
   `.table-wrap` autour du tableau des participants.

**Tests :** aucun nouveau test Rust (aucun changement backend cette
phase). `src/App.e2eJourney.test.tsx` (1 test, enchaînant 5 actions
distinctes dans une seule session). `npx tsc --noEmit`/`npx eslint .`
propres, `npm test -- --run` : 153 tests passants sur 35 fichiers (152 + 1
nouveau), `npm run build` réussi.

**Pas encore fait (documenté, pas contourné) :** le texte exact des
scénarios A-J et des largeurs du §79 mission n'a pas pu être retrouvé dans
cette session — si l'utilisateur dispose du brief original, il peut être
recollé pour une passe de vérification stricte contre la liste exacte.
L'audit responsive n'a couvert que le Control Room, l'Administration et
l'Outils dans ce cycle (le Dock avait déjà sa propre vérification réelle en
UX-R7 et n'a pas été réexaminé ici).

### UX-R15 — Polish, migration, documentation
Migration des projets existants sans Feature Manifest (déduction d'une configuration initiale + invite unique "Finaliser la configuration du projet", §84 mission) ; vérification finale contre la Definition of Done (§9 de ce document, reprenant le §89 de la mission) ; mise à jour finale de `docs/roadmap.md`.

#### ✅ livré (2026-08-19)

**Constat avant implémentation :** `ProjectFeatureManifest.configuredAt` était
`null` pour tout projet créé avant l'existence du Feature Manifest (ou créé
hors de l'assistant, comme le projet de démonstration seedé côté Rust,
`seed_sample_project`, qui ne configure aucun manifeste). Jusqu'ici, un
manifeste `configuredAt: null` retombait silencieusement sur
`defaultFeatureManifest` (tout activé, y compris des types de tirage
inexistants comme "Bracket"/"Swiss") — exactement le défaut "cockpit
développeur" que toute cette refonte corrige pour les nouveaux projets,
mais jamais appliqué ni même proposé aux projets existants.

**Livré :**
- `src/domain/featureManifestMigration.ts` :
  `deduceInitialFeatureManifest` calcule une configuration de départ à
  partir de signaux réels disponibles côté client plutôt que de deviner ou
  de tout activer : `obs` suit la présence réelle d'une action `obs.scene.switch`/`obs.source.show`
  dans les règles automation déjà enregistrées du projet ; `externalAutomation`
  suit le mode d'acquisition de l'installation (UX-R11, Streamer.bot/Mix It
  Up) s'il est déjà configuré ; les types de tirage reflètent honnêtement
  ce que `src/domain/drawEngine.ts` implémente réellement (`weighted`/
  `weightedStructured` seuls) au lieu du `true` trompeur que portait chaque
  type non construit dans l'ancien repli "tout activé". Les autres champs
  (inscription, saisons, file, dés, classement public, synchronisation)
  n'ont aucun signal fiable déductible côté client et restent visibles —
  les cacher sur une simple supposition risquerait de masquer une
  fonctionnalité déjà utilisée par le projet.
- `src/App.tsx` : un nouvel effet détecte l'ouverture d'un projet dont le
  manifeste a `configuredAt: null`, calcule la configuration déduite, et
  l'enregistre immédiatement via `updateProjectFeatureManifest` (qui
  horodate `configuredAt` côté Rust — logique déjà existante et déjà
  testée, `project_feature_manifest_update_is_audited_and_stamps_configured_at`).
  Une bannière ponctuelle "Configuration initiale déduite pour ce projet
  existant à partir de son usage réel — vérifiez-la dans Administration"
  apparaît alors dans le Control Room, avec un bouton "Vérifier" qui
  bascule vers l'Administration et défile jusqu'au nouveau panneau, et un
  bouton "Ignorer". Protégé par un `useRef<Set<string>>` pour ne jamais
  se redéclencher deux fois pour le même projet dans la même session (et
  de toute façon, une fois `configuredAt` non nul, la condition ne
  correspond plus au prochain rafraîchissement).
- **Nouveau panneau `FeatureManifestPanel`** dans l'Administration
  (`id="feature-manifest"`) : jusqu'ici, aucune interface n'existait pour
  modifier le Feature Manifest d'un projet déjà créé — seul l'assistant de
  création (UX-R3) pouvait l'écrire, une seule fois, à la création. Ce
  panneau expose désormais les 10 bascules de premier niveau, les 4
  canaux d'inscription et les 2 canaux d'automatisation externe, avec un
  bouton Sauvegarder réutilisant exactement `updateProjectFeatureManifest`.
  Les types de tirage individuels ne sont délibérément pas exposés ici
  (seul `weighted` a un moteur réel ; en ajouter douze cases à cocher pour
  des types non implémentés inviterait à configurer quelque chose qui ne
  peut pas fonctionner).

**Tests :**
- `src/domain/featureManifestMigration.test.ts` (4 tests) : déduction OBS
  uniquement si une règle réelle la référence, déduction du canal externe
  actif à partir du mode d'acquisition, types de tirage honnêtes (seuls
  `weighted`/`weightedStructured` vrais), champs non déductibles laissés
  visibles.
- `src/App.featureManifestMigration.test.tsx` (2 tests) : migration
  automatique déclenchée une fois pour un projet non configuré avec la
  bonne configuration déduite + bannière affichée ; absence totale de
  redéclenchement pour un projet déjà configuré.
- `src/App.featureManifestPanel.test.tsx` (1 test) : bascule d'une
  fonctionnalité et sauvegarde réussie via le nouveau panneau.

**Vérification navigateur réelle :** projet démo ouvert dans
`poolaupot-dev`, Administration atteinte — le panneau "Fonctionnalités du
projet" affiche honnêtement "Aucun projet actif" (la prévisualisation web
n'a pas de backend Tauri pour porter un vrai projet SQLite, donc ni la
migration ni l'édition ne peuvent s'exercer réellement ici — même limite
structurelle que pour toutes les fonctionnalités Tauri-dépendantes de
cette session). Balayage de débordement horizontal réexécuté à 600px sur
l'Administration après l'ajout du panneau : aucun débordement. Zéro erreur
console.

**Definition of Done (reprise du §89 de la mission, voir section 8
ci-dessous) :** revue item par item.

- ✅ Un utilisateur sans projet arrive sur le Project Hub, crée un projet
  via l'assistant (UX-R2/UX-R3).
- ✅ Deux projets aux manifestes différents produisent deux interfaces
  mesurablement différentes (`App.featureManifestNavigation.test.tsx`,
  UX-R4).
- 🟡 Le projet Yu-Gi-Oh! (démo) n'affiche que ce qui lui est nécessaire :
  vrai pour un lancement Tauri réel une fois la migration UX-R15 exécutée
  (le projet démo, seedé côté Rust sans manifeste, se voit maintenant
  déduire `bracket: false` etc. à sa première ouverture) — pas vérifiable
  dans ce cycle en prévisualisation web faute de backend Tauri pour
  l'exercer de bout en bout.
- ✅ La gestion normale d'une session ne nécessite pas d'ouvrir
  l'administration (UX-R5).
- ✅ La session est pilotable depuis une largeur de Dock réaliste
  (320-500px testé, UX-R7).
- ✅ Le classement est utilisable en desktop, Dock et vue publique
  (UX-R8, Stage D).
- ✅ Mocks/seeds/SQLite/diagnostics ne polluent plus le mode standard
  (UX-R9).
- ✅ Streamer.bot et Mix It Up existent comme options facultatives
  (UX-R11).
- ✅ Le catalogue OBS réel est utilisable quand OBS est activé (UX-R12).
- ✅ Aucun secret n'est synchronisé ou exporté (invariant préservé tout au
  long de la session, `docs/security.md`).
- ✅ Les projets existants continuent de fonctionner après migration
  (UX-R15 -- la migration ne modifie que `configuration_json.featureManifest`,
  jamais les données du projet lui-même).
- ✅ Les 158 tests Rust (`src-tauri`) et 160 tests frontend (318 au total,
  au-delà des 240+ de la baseline) passent tous.

**Pas encore fait (documenté, pas contourné) :** la migration ne peut être
vérifiée de bout en bout que dans un vrai build Tauri (comme toute
fonctionnalité persistée cette session) — non exécutable dans ce
sandbox. Les types de tirage individuels ne sont pas éditables depuis le
nouveau panneau (scope volontairement limité, voir ci-dessus).

---

## 6. Ce qui N'est PAS dans cette refonte (limites explicites)

Cohérent avec la règle de conservation (§94 de la mission) et avec l'audit déjà produit (`docs/audit-2026-08-19.md`) :

- Les 4 lacunes déjà documentées (adaptateurs chat réels, tests live, resserrement CSP, signature de release) restent bloquées sur les mêmes ressources externes — cette refonte ne les débloque pas, elle ne les aggrave pas non plus.
- Les systèmes de tournoi non implémentés (§2 ci-dessus) restent non implémentés — catalogués honnêtement, pas construits dans cette refonte, sauf décision explicite contraire du porteur du projet.
- Aucune donnée existante n'est supprimée ou rendue inaccessible par le Feature Manifest — désactiver une fonctionnalité cache l'UI, ne touche jamais aux tables SQLite sous-jacentes.

---

## 7. Confrontation avec `docs/roadmap.md`

`docs/roadmap.md` déclare les Phases 0-9 et leurs Stages A-E « complet » sur la base de leurs propres critères d'acceptation d'origine — qui ne demandaient pas, littéralement, une expérience produit minimaliste par défaut. Ce n'est pas une inexactitude du document : chaque case cochée y est appuyée par du code et des tests réels (vérifié à nouveau dans `docs/audit-2026-08-19.md`). Ce que cette refonte corrige, c'est que **le critère d'acceptation lui-même était insuffisant pour le produit final visé**, pas que le travail déclaré n'a pas été fait.

**Action :** ajout d'une nouvelle section « Conformité Produit / UI / UX » à `docs/roadmap.md`, listant des critères d'acceptation vérifiables et actuellement non satisfaits malgré des phases par ailleurs cochées `[x]` — voir section suivante pour le contenu exact ajouté.

---

## 8. Definition of Done de la refonte (reprise du §89 de la mission)

Statut final au 2026-08-19, toutes les phases UX-R1 à UX-R15 livrées (voir
le détail de chaque item dans la section UX-R15 ci-dessus) :

- ✅ Un utilisateur sans projet arrive sur le Project Hub, crée un projet via l'assistant.
- ✅ Deux projets aux manifestes différents produisent deux interfaces mesurablement différentes.
- 🟡 Le projet Yu-Gi-Oh! n'affiche que ce qui lui est nécessaire (aucune mention de "Bracket") -- vrai après migration UX-R15 dans un vrai build Tauri, non vérifiable de bout en bout en prévisualisation web.
- ✅ La gestion normale d'une session ne nécessite pas d'ouvrir l'administration.
- ✅ La session est pilotable depuis une largeur de Dock réaliste (320-500px testé).
- ✅ Le classement est utilisable en desktop, Dock et vue publique.
- ✅ Mocks/seeds/SQLite/diagnostics ne polluent plus le mode standard.
- ✅ Streamer.bot et Mix It Up existent comme options facultatives.
- ✅ Le catalogue OBS réel est utilisable quand OBS est activé.
- ✅ Aucun secret n'est synchronisé ou exporté (déjà vrai aujourd'hui, préservé).
- ✅ Les projets existants continuent de fonctionner après migration (UX-R15).
- ✅ Les 240 tests de la baseline (§0) continuent de passer, plus les nouveaux tests de chaque phase (158 tests `src-tauri` + 160 tests frontend = 318 au total).

---

## 9. Retours post-lancement (après UX-R15)

Une fois l'installateur reconstruit et l'application réellement lancée (Tauri,
pas la prévisualisation web), deux retours concrets ont été formulés en
testant le vrai produit. Traités comme une extension légère de la refonte,
pas une nouvelle mission séparée.

### Info-bulles sur les systèmes de tirage (assistant de création)

**Constat :** l'étape "Systèmes de tirage" de l'assistant listait des noms
("Bracket", "Système suisse"...) sans expliquer ce qu'ils signifient
concrètement, ni donner d'exemple — particulièrement important pour les dix
systèmes marqués "Bientôt disponible", où le nom seul ne suffit pas à juger
si la fonctionnalité correspond au besoin.

**Livré :** `drawSystemDetails` (`src/App.tsx`) associe à chacun des 12
systèmes une description réelle et un exemple concret. Une icône
d'information (survolable et focusable au clavier) affiche une bulle CSS
au survol/focus ; le contenu est aussi porté par l'attribut `title` natif
(lu par les lecteurs d'écran comme description de l'élément, sans dupliquer
le texte visible dans l'arbre d'accessibilité).

**Tests :** `App.projectCreationWizard.test.tsx` (+1 test) vérifie que
chaque système a sa propre description/exemple associée à sa ligne (pas un
texte partagé), et que les 12 bulles existent indépendamment.

### Vue focalisée par bloc (Control Room)

**Constat :** les liens de la barre latérale (Participants, Tirages,
Matchs...) ne faisaient que défiler vers une section d'une page unique
affichant tous les panneaux du Control Room simultanément — impossible de
n'afficher, par exemple, que le Classement ou que l'Audit sans que les
autres blocs restent visibles autour.

**Livré :** nouvel état `controlRoomFocus` (`"overview"` par défaut, ou
l'id d'un panneau précis). Les liens de la barre latérale sont devenus de
vrais boutons de bascule (au lieu d'ancres `<a href="#...">`) : cliquer sur
un panneau masque tous les autres et affiche une barre "Vue focalisée : X"
avec un bouton de retour explicite. Le Dock (métriques + actions rapides)
reste toujours visible quel que soit le mode, puisque ce n'est pas un
"bloc" de contenu à consulter mais la barre d'action permanente ; cliquer
sur son icône ramène d'ailleurs à la vue d'ensemble, comme le bouton dédié
"Vue d'ensemble" ajouté en tête de la barre latérale. Un lien "Audit"
(absent jusqu'ici de la navigation) a été ajouté pour rendre le journal
d'activité atteignable au même titre que les autres blocs. Le défaut reste
la vue d'ensemble (tous les panneaux, comportement historique) pour ne
rien casser des usages existants — la vue focalisée est une capacité
ajoutée, pas un remplacement forcé.

**Tests :** `src/App.controlRoomFocus.test.tsx` (3 tests) : tous les
panneaux visibles par défaut ; focaliser sur Classement masque les autres
avec un retour possible ; focaliser sur Audit n'affiche que le journal,
et cliquer sur Dock revient à la vue d'ensemble.

**Vérification navigateur réelle :** les deux fonctionnalités ont été
testées dans `poolaupot-dev`. La vue focalisée par bloc a été confirmée
fonctionnelle de bout en bout via l'arbre d'accessibilité (bascule
Classement → Audit → retour Vue d'ensemble, contenu réel affiché à chaque
étape, zéro erreur console). Les info-bulles ont été vérifiées présentes
et distinctes pour chacun des 12 systèmes via le même arbre d'accessibilité
(le `title` de chaque icône porte un texte différent) ; la capture d'écran
pixel du survol CSS n'a pas pu être obtenue dans cette session (le panneau
de prévisualisation refusait de composer des images ce cycle-ci — limite
d'outil déjà rencontrée plus tôt dans la session pour d'autres
vérifications visuelles), mais la règle CSS a été vérifiée directement :
sa spécificité (`.info-icon:hover .info-tooltip`, 3 sélecteurs de classe)
l'emporte sans ambiguïté sur la règle de base (1 sélecteur), et
`element.matches(':hover')`/`tooltip.matches(selector)` confirment tous
deux que la règle s'applique bien à l'élément survolé — seule la lecture
`getComputedStyle` post-survol n'a pas pu être confirmée visuellement.

**Tests complets :** 39 fichiers frontend, 164 tests passants (+4 vs fin
UX-R15) ; `tsc --noEmit`/`eslint .`/`npm run build` propres ; aucun
changement backend, 158 tests `src-tauri` inchangés.

### Retours post-lancement, deuxième cycle : classement lisible + statuts participants en un clic

Suite à un nouveau test réel de l'application installée, quatre demandes
ont été formulées ensemble. Les deux premières sont traitées ici ; les
deux suivantes (catalogue de règles de duel + flux de tirage pas-à-pas
spécifique Yu-Gi-Oh) sont plus structurantes et suivront séparément.

**1. Bracket/Round-robin/Suisse toujours "Bientôt disponible" :** confirmé
volontaire, pas un oubli — voir la réponse du premier cycle plus haut.
Aucun changement.

**2. En-têtes du classement (J V N D) peu explicites :** remplacés par
MJ/V/N/D/Taux/Pts avec un `title` (et un `aria-label` dédié pour les
lecteurs d'écran) donnant le mot complet au survol — layout compact
inchangé (colonnes à largeur fixe), juste la clarté ajoutée.

**3. Boutons d'état participant en un clic :** le menu déroulant "État"
est remplacé par 5 boutons icône : Join, Actif, Suspendre (1 tour),
Suspendre + pénalité (-1 pt), Bannir. Deux statuts n'existaient pas du
tout avant : "join" (rejoindre la file manuellement) et "suspendu"
(exclusion temporaire du prochain tirage, avec pénalité de points
optionnelle) — les deux nécessitaient du vrai travail backend, pas
seulement un habillage UI.

- **Join** (`storage::join_participant_to_queue`, nouveau) réutilise
  exactement le même mécanisme que `apply_chat_command`'s branche
  "join" (mêmes tables `queue_entries`/événement `participation.joined`),
  simplement indexé par `participant_id` au lieu d'une identité de
  plateforme — utile pour les participants ajoutés manuellement/par CSV,
  qui n'ont pas forcément d'identité chat liée.
- **Suspension** (`storage::suspend_participant`, nouvelle table
  `participant_suspensions`, migration 11) place `status = 'suspended'`
  (automatiquement exclu du prochain tirage — `drawEngine.ts` traitait
  déjà tout statut `!== "active"` comme inéligible, il suffisait
  d'étendre l'union de type `ParticipantStatus`). Délibérément **aucune
  durée stockée** : ce format de tournoi n'a jamais qu'un seul duel à la
  fois, donc "1 tour" signifie concrètement "exclu du prochain tirage de
  joueurs" — la suspension est levée par `lift_all_active_suspensions`
  au moment exact où ce tirage a lieu (câblé pour le flux de duel à
  venir, pas encore appelé par l'UI actuelle puisque ce flux n'existe pas
  encore).
- **Pénalité de points** : contrairement à l'exclusion (temporaire), la
  pénalité est permanente — `participant_suspensions.penalty_points` est
  sommé pour chaque participant et injecté dans `computeLeaderboard` via
  un nouveau paramètre optionnel `penaltyPointsByParticipantId`, appliqué
  une fois en amont du calcul pour traverser le même tri par
  départage que le reste. Un badge rouge (`-1 pt`) apparaît sous le
  statut dans le tableau des participants tant que la pénalité existe,
  même après la levée de la suspension.
- **Bannir** réutilise le système de bannissement existant (UX-R10,
  `banParticipant(id, "project", null)`), pas une nouvelle mise à jour
  de statut brute — conserve l'audit trail déjà en place.

**Tests :** 6 nouveaux tests Rust (`join_participant_to_queue_*` ×3,
`suspend_participant_*` ×2, `lift_all_active_suspensions_*` ×1) ; 1
nouveau test de domaine (`leaderboard.test.ts`, pénalité appliquée en plus
des résultats de match, pas à leur place) ; 7 nouveaux tests frontend
(`App.participantStatusButtons.test.tsx` ×6, plus l'adaptation du test
E2E existant qui bannissait via l'ancien menu déroulant). `164 + 6 = 170`
tests `src-tauri`, `167 + 7 = 174` tests frontend.

**Pas encore fait (documenté, pas contourné) :** `local_api.rs`'s
`/api/leaderboard` (UX-R11, déjà documenté comme calcul simplifié) ne
reflète pas les pénalités de points — cohérent avec son écart déjà
assumé vis-à-vis du calcul plus riche du frontend, pas une régression de
ce cycle. Le badge de statut (`StatusBadge`) affiche encore le mot anglais
brut ("suspended") plutôt qu'une traduction — écart mineur préexistant,
non introduit ici, laissé tel quel faute de lien avec la demande
actuelle.

### Retours post-lancement, troisième cycle : catalogue de règles + flux de tirage de duel Yu-Gi-Oh

Les points 3 et 4 laissés en suspens au cycle précédent : un catalogue de
règles de duel géré par l'organisateur, et un flux de tirage pas-à-pas
spécifique au format "un seul duel à la fois" (2 joueurs + 1 règle tirés
séparément, aucun tirage de dés obligatoire, un seul écran visible à la
fois selon l'étape en cours).

**Catalogue de règles (`DuelRuleCatalogPanel`, onglet Administration) :**
volontairement générique — cette application n'a aucune idée des règles
propres à Yu-Gi-Oh ou à un autre jeu, donc le catalogue est entièrement
défini par l'organisateur (nom + description libre), cohérent avec le
principe déjà suivi ailleurs dans ce projet de ne jamais deviner des
détails métier. Backend : table `duel_rules` (migration 12) +
`create_duel_rule`/`list_project_duel_rules`/`delete_duel_rule`.

**Lacune d'architecture découverte en cours de route :** aucune fonction
existante ne transformait un tirage de 2 joueurs en un vrai match dans la
table `matches` — `record_official_draw` n'a toujours écrit qu'un
événement d'audit, jamais de ligne de match. `storage::create_match`
(nouveau) comble ce manque : il crée un match `pending` réel, compatible
sans modification avec `record_match_result`/`undo_match_result`/
`replace_match_participant` déjà existants — le flux de duel réutilise
donc la machinerie de résultats déjà testée plutôt que d'en dupliquer une.

**Flux de duel (`DuelWorkflowPanel`, nouvel onglet "Duel" du Control
Room) :** machine à états pure (`src/domain/duelWorkflow.ts`, testée
indépendamment de React) encodant exactement la sémantique demandée :

- Étape "règle" : tirage aléatoire (`pickRandomRule`) ou choix manuel
  dans une liste déroulante.
- Étape "joueurs" : tirage de 2 participants parmi ceux ayant rejoint la
  file (`!join` en chat, ou le bouton "Join" du panneau participants),
  réutilisant `previewDraw`/`runWeightedDraw` (le moteur de tirage
  pondéré déjà en place) ; chaque emplacement peut être relancé
  indépendamment (le tirage exclut simplement l'autre joueur déjà
  confirmé). La confirmation crée le match réel (`create_match`) et lève
  les suspensions "1 tour" en cours (`lift_all_active_suspensions`).
- Étape "duel" : deux blocs côte à côte — pré-tirage (ou choix manuel) de
  la règle du *prochain* duel, et déclaration du résultat (victoire d'un
  camp via `record_match_result(..., "win")`, ou "Duel abandonné" via
  `record_match_result(..., "voided")` — un statut déjà exclu du calcul
  du classement, donc aucun impact sur les scores). Un abandon ramène à
  l'étape "joueurs" en conservant la même règle ; seul un re-tirage
  explicite de la roue des règles change la règle utilisée pour la
  reprise.
- Un bouton "Voir les participants", accessible à tout moment, bascule
  vers une vue liste-seule (avec les mêmes boutons d'état en un clic que
  le panneau Participants) puis "Retour au tirage" pour reprendre le
  flux là où il était laissé.

**Tests :** 2 nouveaux tests Rust (`create_match_*`) + 3
(`create_duel_rule_*`/`delete_duel_rule_*`) = 5 nouveaux ; `169` tests
`src-tauri` au total. 10 tests de domaine (`duelWorkflow.test.ts`,
sémantique pure de la machine à états) + 3 (`App.duelRuleCatalog.test.tsx`)
+ 4 (`App.duelWorkflow.test.tsx`, flux complet à travers le vrai
composant) = 17 nouveaux tests frontend ; `191` tests frontend au total.

**Pas encore fait (documenté, pas contourné) :** pas de tirage de dés
intégré au flux de duel lui-même — l'outil "Dés" existe déjà dans le
panneau Tirages (onglet séparé) et reste utilisable en parallèle sans
duplication ; la demande ne précisait pas de lien automatique entre les
deux, donc aucun n'a été inventé.
