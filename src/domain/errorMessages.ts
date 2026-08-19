// UX-R9: raw StorageError text (see src-tauri/src/storage.rs's Display
// impl -- "not found: …", "sqlite error: …", etc.) crossed straight into
// the UI unfiltered. This maps the known technical prefixes to a human
// French summary, keeping the original string as `detail` for an
// "Afficher le diagnostic" reveal rather than discarding it -- an
// organizer chasing a real bug still needs the exact error somewhere.
export interface HumanizedError {
  summary: string;
  detail: string | null;
}

const KNOWN_PREFIXES: Array<{ prefix: string; summary: string }> = [
  { prefix: "not found: ", summary: "Introuvable en base locale" },
  { prefix: "sqlite error: ", summary: "Erreur de base de données locale" },
  { prefix: "filesystem error: ", summary: "Erreur d'accès au disque" },
  { prefix: "path error: ", summary: "Chemin de fichier invalide" },
  { prefix: "json error: ", summary: "Données locales corrompues" },
  { prefix: "invalid export: ", summary: "Export invalide" },
  { prefix: "invalid input: ", summary: "Entrée invalide" }
];

export function humanizeStorageError(raw: string): HumanizedError {
  for (const { prefix, summary } of KNOWN_PREFIXES) {
    if (raw.startsWith(prefix)) {
      return { summary, detail: raw };
    }
  }

  return { summary: raw, detail: null };
}
