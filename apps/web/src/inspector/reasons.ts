import type { AnswerView, StepView, ValueView } from "#src/generated/protocol";
import { labels } from "../labels";

/** One of the four sources of a value, as the panel shows it. */
export type ReasonBox = {
  title: string;
  lines: string[];
  state: "answered" | "asked" | "skipped";
};

function said(answers: AnswerView[]): AnswerView | undefined {
  return answers.find((answer) => answer.value !== null);
}

/** The four sources in the order they are asked; the last one asked gave the value. */
export function reasonBoxes(value: ValueView, name: string, birthProfile: string): ReasonBox[] {
  const last = value.steps.at(-1)?.source;
  const own = value.steps.find((step) => step.source === "own");
  const birth = value.steps.find((step) => step.source === "birth");
  const homes = value.steps.filter(
    (step): step is Extract<StepView, { source: "home" }> => step.source === "home",
  );
  const fallback = value.steps.find((step) => step.source === "default");
  // The default is only reached once every home was asked.
  const askedHomes = homes.length > 0 || fallback !== undefined;

  const box = (source: StepView["source"], title: string, lines: string[] | null): ReasonBox => ({
    title,
    lines: lines ?? [labels.notAsked],
    state: lines === null ? "skipped" : last === source ? "answered" : "asked",
  });

  const birthAnswer = birth && said(birth.answers);
  const homeLines = homes.map(({ place }) => {
    if (place.own !== null) return `${place.home.name} : ${place.own}`;
    const answer = said(place.profiles);
    if (!answer) return `${place.home.name} : ${labels.nothing}`;
    return `${place.home.name} (profil ${answer.profile}) : ${answer.value}`;
  });

  return [
    box("own", labels.ownStep(name), own ? [own.value ?? labels.none] : null),
    box(
      "birth",
      labels.birthStep(birthProfile),
      birth
        ? [
            birthAnswer
              ? `${birthAnswer.profile} : ${birthAnswer.value}`
              : labels.silent(value.name),
          ]
        : null,
    ),
    box(
      "home",
      labels.homeStep,
      askedHomes ? (homeLines.length > 0 ? homeLines : [labels.homeless]) : null,
    ),
    box(
      "default",
      labels.defaultStep,
      fallback ? [`${fallback.answer.profile} : ${fallback.answer.value ?? "0"}`] : null,
    ),
  ];
}

/** Whether the limits of the entity changed what the answering source said. */
export function isLimited(value: ValueView): boolean {
  const last = value.steps.at(-1);
  if (!last) return false;
  let source: string | null | undefined;
  if (last.source === "own") source = last.value;
  else if (last.source === "birth") source = said(last.answers)?.value;
  else if (last.source === "home") source = last.place.own ?? said(last.place.profiles)?.value;
  else source = last.answer.value ?? "0";
  return source !== value.value;
}
