import type { ObsCatalogSnapshot } from "../domain/obsCatalog";

export function buildMockObsCatalogSnapshot(
  fetchedAt = new Date().toISOString()
): ObsCatalogSnapshot {
  return {
    mode: "mock",
    fetchedAt,
    scenes: [
      {
        name: "Stream principal",
        sources: ["Camera", "Chat", "Overlay tirage"]
      },
      {
        name: "Tirage live",
        sources: ["Overlay tirage", "Tirage résultat"]
      },
      {
        name: "Intermission",
        sources: ["Planning", "Chat"]
      },
      {
        name: "Classement",
        sources: ["Tableau classement"]
      }
    ]
  };
}
