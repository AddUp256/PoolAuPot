# Automation and OBS

PoolAuPot now has a local automation validator for preparing OBS and media actions before a real OBS WebSocket adapter is connected.

## Rule Model

Automation rules have:

- an id and label;
- an enabled flag;
- a trigger such as `participation.joined`, `draw.completed`, `match.result.recorded` or `manual`;
- an ordered action list.

Current action kinds:

- `obs.scene.switch`
- `obs.source.show`
- `media.play`
- `wait`
- `variable.set`
- `automation.run`

## Persistence

Automation rules are now project data. SQLite schema version 5 adds an `automation_rules` table keyed by project and rule id.

The Tauri layer exposes:

- `get_project_automation_rules`
- `update_project_automation_rules`

Updates replace the project's rule set transactionally and write an `automation.rules.changed` event. The stored payload is validated for duplicate ids, supported triggers, supported action kinds, sane wait durations and secret-like fields. OBS credentials, OAuth tokens and other adapter secrets are still forbidden in SQLite and project exports.

Portable `.poolaupot.json` exports now include `automationRules`. Mock runs, mock dispatch receipts and OBS credentials are not exported as project configuration.

## Validator

`validateAutomationRules` checks rules against a local catalog of known OBS scenes, OBS sources, media ids and variables. The OBS portion can now be hydrated from a mocked scene/source snapshot before a real WebSocket adapter is connected.

It currently detects:

- duplicate or incomplete rule ids;
- unknown OBS scenes;
- unknown OBS sources within a known scene;
- unknown media ids;
- media actions while media playback is disabled;
- motion-heavy media while reduced motion is enabled;
- invalid wait durations;
- unknown variables;
- unknown target automation rules;
- direct or indirect automation loops.

## UI Surface

The Automation panel shows:

- the current automation rule source and persistence controls;
- rule activation toggles and trigger selectors backed by the same persisted rule set;
- media enabled/disabled;
- reduced-motion mode;
- OBS catalog state and mock sync;
- the selected trigger to prepare;
- a mock execution plan that can be armed and stepped through when all reachable rules are valid;
- the current mock run state and operator decisions;
- the derived mock effect journal for commands that would be sent later;
- a dispatch preflight showing which effects are ready for adapter handoff;
- the latest mock dispatch receipt batch;
- a readiness checklist aggregating validation, OBS catalog, run, effects, dispatch and receipts;
- valid rule count;
- error and warning counts;
- each sample rule state;
- the first validation issues.

## OBS Catalog

`mergeObsCatalogIntoAutomationCatalog` replaces the static OBS scene/source list with a synchronized snapshot when one exists. Without a snapshot, the app keeps the local seed catalog so the validator remains usable.

`summarizeObsCatalogHealth` models the current catalog boundary:

- `disconnected` before the first sync;
- `mock` after the local mock adapter provides scenes and sources;
- `connected` for a future fresh live catalog;
- `stale` when a live snapshot is older than the freshness window;
- `error` while preserving any cached catalog for validation.

The current mock adapter returns scene/source names only. It does not store OBS credentials and does not open an OBS WebSocket connection.

## Mock Execution Plan

`prepareAutomationExecutionPlan` converts enabled rules for a trigger into ordered, confirmable steps. Rules with validation errors are blocked, while warnings remain visible without blocking the plan.

The plan currently:

- filters rules by trigger;
- expands enabled `automation.run` references;
- skips disabled nested rules;
- blocks any reachable rule with validation errors;
- marks OBS and media actions as requiring confirmation;
- keeps wait and variable actions as automatic steps.

## Mock Run

`createAutomationRun` turns a ready plan into local execution state. Wait and variable steps are marked automatic immediately. OBS and media steps wait for an explicit operator decision.

The UI can now:

- arm a valid plan into a mock run;
- confirm a pending step;
- skip a pending step;
- complete the run once no pending step remains.

## Mock Effect Journal

`buildAutomationRunEffects` derives the commands that would be handed to future adapters from the current run:

- automatic wait and variable steps appear as mock effects as soon as the run is armed;
- confirmed OBS and media steps appear after operator approval;
- pending and skipped steps produce no effect;
- blocked runs produce no effect.

Each effect keeps the structured action payload from the plan, including scene names, source names, media ids, wait durations or variable assignments. This is still dry-run logic: confirming an OBS or media step records a local mock effect only; it does not yet open an OBS WebSocket connection or play local media.

## Dispatch Preflight

`prepareAutomationDispatchPlan` maps mock effects to their future adapter boundary:

- OBS scene/source effects target the `obs` adapter;
- media effects target the `media` adapter;
- waits target the local `timer` adapter;
- variable assignments target the local `variable` adapter.

Each item is marked ready when the adapter is available in `mock` or future `live` mode, and blocked when the adapter is unavailable. The UI derives current capabilities from local state: OBS becomes available after mock catalog sync, media follows the media toggle, and timer/variable dispatch remains locally mocked.

This is a preflight only. It does not send WebSocket commands, play files or mutate project data.

## Mock Dispatch Receipts

`createAutomationDispatchBatch` records a local receipt batch from the current dispatch plan:

- ready items become `mocked` receipts;
- blocked items become `blocked` receipts with their adapter reason;
- empty plans produce an empty batch;
- mixed plans keep both successful mock receipts and blocked diagnostics.

The Automation panel exposes this through the "Émettre mock" action. The batch is reset when the run or dispatch preflight changes, because it only describes the current local simulation.

## Readiness Checklist

`buildAutomationReadinessReport` aggregates the current automation chain into operator-facing checks:

- rule validation;
- OBS catalog state;
- execution plan state;
- mock run state;
- mock effects;
- dispatch preflight;
- mock dispatch receipts.

The report returns a global status of `ready`, `attention` or `blocked`, plus per-check details. It is intended as the automation slice of the future "Vérifier le projet" workflow before a live session.

## Next Live Boundaries

- Store OBS credentials outside SQLite and exports.
- Replace the mock scene/source reader with a local OBS WebSocket adapter.
- Execute armed plans through explicit operator confirmation before full automation is enabled.
- Add field-level rule editing once the persisted rule contract is stable.
