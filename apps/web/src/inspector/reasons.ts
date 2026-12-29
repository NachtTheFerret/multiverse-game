import type { AnswerView, StepView, ValueView } from "#src/generated/protocol";
import { labels } from "../labels";

/** A line of a source; `value` is set on the one that answered, to stand out. */
export type ReasonLine = { text: string; value?: string };

/** One of the sources of a value, as the panel shows it. */
export type ReasonBox = {
  title: string;
  lines: ReasonLine[];
  state: "answered" | "asked" | "skipped";
};

function said(answers: AnswerView[]): AnswerView | undefined {
  return answers.find((answer) => answer.value !== null);
}

function splitValue(text: string): [string, string | undefined] {
  const at = text.lastIndexOf(" : ");
  return at === -1 ? [text, undefined] : [text.slice(0, at + 3), text.slice(at + 3)];
}

function broughtLine(answers: AnswerView[], property: string): string {
  const answer = said(answers);
  return answer ? `${answer.profile} : ${answer.value}` : labels.silent(property);
}

/** The sources in the order they are asked; the last one asked gave the value. */
export function reasonBoxes(value: ValueView, name: string, birthProfile: string): ReasonBox[] {
  const last = value.steps.at(-1)?.source;
  const own = value.steps.find((step) => step.source === "own");
  const birth = value.steps.find((step) => step.source === "birth");
  const bringer = value.steps.find((step) => step.source === "brought");
  const homes = value.steps.filter(
    (step): step is Extract<StepView, { source: "home" }> => step.source === "home",
  );
  const fallback = value.steps.find((step) => step.source === "default");
  const remembered = value.steps.find((step) => step.source === "remembered");
  // The default is only reached once every home was asked.
  const askedHomes = homes.length > 0 || fallback !== undefined || remembered !== undefined;

  const box = (source: StepView["source"], title: string, lines: string[] | null): ReasonBox => {
    // What a home left behind gave is shown with the homes.
    const from = last === "remembered" ? "home" : last;
    const state = lines === null ? "skipped" : from === source ? "answered" : "asked";
    const texts = lines ?? [labels.notAsked];
    return {
      title,
      state,
      // The last line of the answering source is the one that gave the value.
      lines: texts.map((text, index) => {
        const answer = state === "answered" && index === texts.length - 1;
        const [before, given] = answer ? splitValue(text) : [text, undefined];
        return given === undefined ? { text: before } : { text: before, value: given };
      }),
    };
  };

  const birthAnswer = birth && said(birth.answers);
  const homeLines = homes.map(({ place }) => {
    if (place.own !== null) return `${place.home.name} : ${place.own}`;
    const answer = said(place.profiles);
    if (!answer) return `${place.home.name} : ${labels.nothing}`;
    return `${place.home.name} (profil ${answer.profile}) : ${answer.value}`;
  });

  if (remembered) homeLines.push(`${labels.remembered} : ${remembered.value}`);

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
    ...(bringer
      ? [
          box("brought", labels.broughtStep(bringer.answers[0]?.profile ?? ""), [
            broughtLine(bringer.answers, value.name),
          ]),
        ]
      : []),
    box(
      "home",
      labels.homeStep,
      askedHomes ? (homeLines.length > 0 ? homeLines : [labels.homeless]) : null,
    ),
    box(
      "default",
      labels.defaultStep,
      fallback ? [`${fallback.answer.profile} : ${fallback.answer.value}`] : null,
    ),
  ];
}
