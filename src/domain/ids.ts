export type EntityId = string;

export function createEntityId(prefix: string): EntityId {
  const uuid = globalThis.crypto?.randomUUID?.() ?? fallbackUuid();
  return `${prefix}_${uuid}`;
}

function fallbackUuid(): string {
  const template = "10000000-1000-4000-8000-100000000000";
  return template.replace(/[018]/g, (digit) => {
    const value = Number(digit);
    const random = Math.floor(Math.random() * 16);
    return (value ^ (random & (15 >> (value / 4)))).toString(16);
  });
}
