import { describe, expect, it } from "vitest";
import { humanizeStorageError } from "./errorMessages";

describe("humanizeStorageError", () => {
  it("translates a raw 'not found' StorageError into a human summary, keeping the raw text as detail", () => {
    const result = humanizeStorageError("not found: project abc123");

    expect(result.summary).toBe("Introuvable en base locale");
    expect(result.detail).toBe("not found: project abc123");
  });

  it("translates every known StorageError prefix from src-tauri/src/storage.rs", () => {
    expect(humanizeStorageError("sqlite error: disk I/O error").summary).toBe(
      "Erreur de base de données locale"
    );
    expect(humanizeStorageError("filesystem error: permission denied").summary).toBe(
      "Erreur d'accès au disque"
    );
    expect(humanizeStorageError("path error: not a directory").summary).toBe(
      "Chemin de fichier invalide"
    );
    expect(humanizeStorageError("json error: unexpected token").summary).toBe(
      "Données locales corrompues"
    );
    expect(humanizeStorageError("invalid export: unknown format").summary).toBe(
      "Export invalide"
    );
    expect(humanizeStorageError("invalid input: name too long").summary).toBe("Entrée invalide");
  });

  it("passes already-human messages through unchanged, with no detail to reveal", () => {
    const result = humanizeStorageError("Expression de dés invalide : jeton inattendu");

    expect(result.summary).toBe("Expression de dés invalide : jeton inattendu");
    expect(result.detail).toBeNull();
  });
});
