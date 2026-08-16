import type { RandomSource } from "./random";

const MAX_EXPLODED_ROLLS_PER_EXPRESSION = 1000;

export type DiceSelectionMode = "keepHighest" | "keepLowest" | "dropHighest" | "dropLowest";
export type DiceSuccessComparison = ">=" | "<=";

export interface DiceSelectionModifier {
  kind: "selection";
  mode: DiceSelectionMode;
  count: number;
}

export interface DiceExplodeModifier {
  kind: "explode";
}

export interface DiceSuccessModifier {
  kind: "success";
  comparison: DiceSuccessComparison;
  target: number;
}

export type DiceModifier = DiceSelectionModifier | DiceExplodeModifier | DiceSuccessModifier;

export interface DiceTerm {
  sign: 1 | -1;
  count: number;
  faces: number;
  modifiers?: DiceModifier[];
}

export interface ConstantTerm {
  sign: 1 | -1;
  value: number;
}

export type DiceExpressionTerm = DiceTerm | ConstantTerm;

export interface DiceRollDiceTermAudit {
  kind: "dice";
  sign: 1 | -1;
  count: number;
  faces: number;
  modifiers: DiceModifier[];
  rolls: number[];
  keptRolls: number[];
  droppedRolls: number[];
  successCount?: number;
  subtotal: number;
}

export interface DiceRollConstantTermAudit {
  kind: "constant";
  sign: 1 | -1;
  value: number;
  subtotal: number;
}

export interface DiceRollAudit {
  expression: string;
  seed: string;
  rolledAt: string;
  terms: Array<DiceRollDiceTermAudit | DiceRollConstantTermAudit>;
  total: number;
}

export function parseDiceExpression(expression: string): DiceExpressionTerm[] {
  const compact = expression.replace(/\s+/g, "").toLowerCase();

  if (compact.length === 0) {
    throw new Error("Expression de dés vide.");
  }

  const terms: DiceExpressionTerm[] = [];
  let index = 0;

  while (index < compact.length) {
    let sign: 1 | -1 = 1;

    if (compact[index] === "+" || compact[index] === "-") {
      sign = compact[index] === "-" ? -1 : 1;
      index += 1;
    }

    const termStart = index;
    const leadingNumber = readUnsignedInteger(compact, index);
    const hasDiceMarker =
      compact[index] === "d" || (leadingNumber !== null && compact[leadingNumber.nextIndex] === "d");

    if (hasDiceMarker) {
      const count = leadingNumber ? leadingNumber.value : 1;
      index = leadingNumber ? leadingNumber.nextIndex : index;

      if (compact[index] !== "d") {
        throw new Error(`Expression de dés invalide près de "${compact.slice(termStart)}".`);
      }

      index += 1;
      const faces = readRequiredUnsignedInteger(compact, index, "faces");
      index = faces.nextIndex;
      const parsedModifiers = readDiceModifiers(compact, index, faces.value);
      index = parsedModifiers.nextIndex;
      validateDiceTerm(count, faces.value, parsedModifiers.modifiers);
      terms.push({
        sign,
        count,
        faces: faces.value,
        ...(parsedModifiers.modifiers.length > 0
          ? { modifiers: parsedModifiers.modifiers }
          : {})
      });
      continue;
    }

    if (leadingNumber) {
      terms.push({ sign, value: leadingNumber.value });
      index = leadingNumber.nextIndex;
      continue;
    }

    throw new Error(`Expression de dés invalide près de "${compact.slice(termStart)}".`);
  }

  return terms;
}

export function rollDiceExpression(
  expression: string,
  random: RandomSource,
  now = new Date().toISOString()
): DiceRollAudit {
  const terms = parseDiceExpression(expression);
  const auditTerms: DiceRollAudit["terms"] = [];
  let total = 0;

  for (const term of terms) {
    if ("faces" in term) {
      const modifiers = term.modifiers ?? [];
      const rolls = rollDiceTerm(term, random);
      const { keptRolls, droppedRolls } = selectRolls(rolls, modifiers);
      const successModifier = modifiers.find(
        (modifier): modifier is DiceSuccessModifier => modifier.kind === "success"
      );
      const successCount = successModifier
        ? countSuccesses(keptRolls, successModifier)
        : undefined;
      const baseSubtotal = successModifier
        ? successCount ?? 0
        : keptRolls.reduce((sum, roll) => sum + roll, 0);
      const subtotal = term.sign * baseSubtotal;
      auditTerms.push({
        kind: "dice",
        sign: term.sign,
        count: term.count,
        faces: term.faces,
        modifiers,
        rolls,
        keptRolls,
        droppedRolls,
        ...(successCount !== undefined ? { successCount } : {}),
        subtotal
      });
      total += subtotal;
    } else {
      const subtotal = term.sign * term.value;
      auditTerms.push({ kind: "constant", sign: term.sign, value: term.value, subtotal });
      total += subtotal;
    }
  }

  return {
    expression,
    seed: random.seed,
    rolledAt: now,
    terms: auditTerms,
    total
  };
}

function readDiceModifiers(
  expression: string,
  startIndex: number,
  faces: number
): { modifiers: DiceModifier[]; nextIndex: number } {
  const modifiers: DiceModifier[] = [];
  let index = startIndex;

  while (index < expression.length && expression[index] !== "+" && expression[index] !== "-") {
    if (expression[index] === "!") {
      modifiers.push({ kind: "explode" });
      index += 1;
      continue;
    }

    const selection = readSelectionModifier(expression, index);
    if (selection) {
      modifiers.push(selection.modifier);
      index = selection.nextIndex;
      continue;
    }

    const success = readSuccessModifier(expression, index, faces);
    if (success) {
      modifiers.push(success.modifier);
      index = success.nextIndex;
      continue;
    }

    throw new Error(`Modificateur de dés invalide près de "${expression.slice(index)}".`);
  }

  return { modifiers, nextIndex: index };
}

function readSelectionModifier(
  expression: string,
  index: number
): { modifier: DiceSelectionModifier; nextIndex: number } | null {
  const token = expression.slice(index, index + 2);
  const modeByToken: Record<string, DiceSelectionMode> = {
    kh: "keepHighest",
    kl: "keepLowest",
    dh: "dropHighest",
    dl: "dropLowest"
  };
  const mode = modeByToken[token];

  if (!mode) {
    return null;
  }

  const count = readRequiredUnsignedInteger(expression, index + 2, "sélection");
  return {
    modifier: { kind: "selection", mode, count: count.value },
    nextIndex: count.nextIndex
  };
}

function readSuccessModifier(
  expression: string,
  index: number,
  faces: number
): { modifier: DiceSuccessModifier; nextIndex: number } | null {
  const comparison = expression.slice(index, index + 2);

  if (comparison !== ">=" && comparison !== "<=") {
    return null;
  }

  const target = readRequiredUnsignedInteger(expression, index + 2, "seuil");

  if (target.value < 1 || target.value > faces) {
    throw new Error("Le seuil de réussite doit être compris entre 1 et le nombre de faces.");
  }

  return {
    modifier: { kind: "success", comparison, target: target.value },
    nextIndex: target.nextIndex
  };
}

function readRequiredUnsignedInteger(
  expression: string,
  index: number,
  label: string
): { value: number; nextIndex: number } {
  const parsed = readUnsignedInteger(expression, index);

  if (!parsed) {
    throw new Error(`Valeur ${label} manquante dans l'expression de dés.`);
  }

  return parsed;
}

function readUnsignedInteger(
  expression: string,
  index: number
): { value: number; nextIndex: number } | null {
  let cursor = index;

  while (cursor < expression.length && /\d/.test(expression[cursor])) {
    cursor += 1;
  }

  if (cursor === index) {
    return null;
  }

  return {
    value: Number(expression.slice(index, cursor)),
    nextIndex: cursor
  };
}

function rollDiceTerm(term: DiceTerm, random: RandomSource): number[] {
  const rolls: number[] = [];
  const exploding = (term.modifiers ?? []).some((modifier) => modifier.kind === "explode");

  for (let dieIndex = 0; dieIndex < term.count; dieIndex += 1) {
    let roll = rollDie(term.faces, random);
    rolls.push(roll);

    while (exploding && roll === term.faces) {
      if (rolls.length >= MAX_EXPLODED_ROLLS_PER_EXPRESSION) {
        throw new Error("Trop de jets explosifs dans l'expression de dés.");
      }

      roll = rollDie(term.faces, random);
      rolls.push(roll);
    }
  }

  return rolls;
}

function selectRolls(
  rolls: number[],
  modifiers: DiceModifier[]
): { keptRolls: number[]; droppedRolls: number[] } {
  const selectionModifier = modifiers.find(
    (modifier): modifier is DiceSelectionModifier => modifier.kind === "selection"
  );

  if (!selectionModifier) {
    return { keptRolls: rolls, droppedRolls: [] };
  }

  const ordered = rolls.map((value, index) => ({ value, index }));
  const byHighest = [...ordered].sort((left, right) => right.value - left.value || left.index - right.index);
  const byLowest = [...ordered].sort((left, right) => left.value - right.value || left.index - right.index);
  const selectedIndexes = new Set<number>();

  if (selectionModifier.mode === "keepHighest") {
    byHighest.slice(0, selectionModifier.count).forEach((roll) => selectedIndexes.add(roll.index));
  } else if (selectionModifier.mode === "keepLowest") {
    byLowest.slice(0, selectionModifier.count).forEach((roll) => selectedIndexes.add(roll.index));
  } else if (selectionModifier.mode === "dropHighest") {
    byHighest.slice(selectionModifier.count).forEach((roll) => selectedIndexes.add(roll.index));
  } else {
    byLowest.slice(selectionModifier.count).forEach((roll) => selectedIndexes.add(roll.index));
  }

  return {
    keptRolls: ordered.filter((roll) => selectedIndexes.has(roll.index)).map((roll) => roll.value),
    droppedRolls: ordered.filter((roll) => !selectedIndexes.has(roll.index)).map((roll) => roll.value)
  };
}

function countSuccesses(rolls: number[], modifier: DiceSuccessModifier): number {
  return rolls.filter((roll) =>
    modifier.comparison === ">=" ? roll >= modifier.target : roll <= modifier.target
  ).length;
}

function rollDie(faces: number, random: RandomSource): number {
  return Math.floor(random.next() * faces) + 1;
}

function validateDiceTerm(count: number, faces: number, modifiers: DiceModifier[] = []): void {
  if (!Number.isInteger(count) || count < 1 || count > 100) {
    throw new Error("Le nombre de dés doit être compris entre 1 et 100.");
  }

  if (!Number.isInteger(faces) || faces < 2 || faces > 10000) {
    throw new Error("Le nombre de faces doit être compris entre 2 et 10000.");
  }

  const selectionModifiers = modifiers.filter((modifier) => modifier.kind === "selection");
  const successModifiers = modifiers.filter((modifier) => modifier.kind === "success");
  const explodeModifiers = modifiers.filter((modifier) => modifier.kind === "explode");

  if (selectionModifiers.length > 1) {
    throw new Error("Un terme de dés ne peut avoir qu'un seul modificateur de sélection.");
  }

  if (successModifiers.length > 1) {
    throw new Error("Un terme de dés ne peut avoir qu'un seul seuil de réussite.");
  }

  if (explodeModifiers.length > 1) {
    throw new Error("Un terme de dés ne peut avoir qu'un seul modificateur explosif.");
  }

  const selectionModifier = selectionModifiers[0] as DiceSelectionModifier | undefined;

  if (!selectionModifier) {
    return;
  }

  if (!Number.isInteger(selectionModifier.count) || selectionModifier.count < 1) {
    throw new Error("Le nombre de dés sélectionnés doit être positif.");
  }

  if (selectionModifier.mode.startsWith("keep") && selectionModifier.count > count) {
    throw new Error("Le nombre de dés gardés ne peut pas dépasser le nombre de dés lancés.");
  }

  if (selectionModifier.mode.startsWith("drop") && selectionModifier.count >= count) {
    throw new Error("Le nombre de dés jetés doit rester inférieur au nombre de dés lancés.");
  }
}
