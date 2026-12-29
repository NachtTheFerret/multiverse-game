import type { EntityView, ValueView } from "#src/generated/protocol";
import { labels } from "#src/labels";
import { shown } from "#src/shown";

import { effectLine, pushLine, signed } from "./movement";
import { reasonBoxes } from "./reasons";

type Props = { view: EntityView; value: ValueView; today: number };

/** Why a value is what it is: at rest, what pushes it, where to, and what the effects add. */
export function Reasons({ view, value, today }: Props) {
  const { movement } = value;
  const pushed = movement.pushes.length > 0;
  const steps = [
    <section key="rest" className="step">
      <h3>1. {labels.restStep}</h3>
      <div>{labels.restSays(shown(movement.rest))}</div>
      <p className="muted">{labels.firstAnswer}</p>
      <ol>
        {reasonBoxes(value, view.name, view.birth_profile).map((box) => (
          <li key={box.title} className={box.state}>
            <b>
              {box.title} {box.state === "answered" && "✓"}
            </b>
            {box.lines.map((line, at) => (
              <div key={`${at} ${line.text}`}>
                {line.text}
                {line.value !== undefined && <b>{line.value}</b>}
              </div>
            ))}
          </li>
        ))}
      </ol>
    </section>,
    pushed && (
      <section key="pushes" className="step pushes">
        <h3>2. {labels.pushStep}</h3>
        {movement.pushes.map((push, at) => {
          const line = pushLine(push);
          return (
            <div key={`${at} ${line.title}`} className="push">
              <span>{line.title}</span>
              <b className={push.amount.startsWith("-") ? "down" : undefined}>{line.amount}</b>
              <small>{line.detail}</small>
              {line.sources.length > 0 && (
                <details>
                  <summary>{labels.who}</summary>
                  {line.sources.map((source) => (
                    <div key={source}>{source}</div>
                  ))}
                </details>
              )}
            </div>
          );
        })}
        <div className="push total">
          <span>{labels.total}</span>
          <b>{signed(movement.total)}</b>
        </div>
      </section>
    ),
    pushed && (
      <section key="target" className="step">
        <h3>3. {labels.targetStep}</h3>
        <div>
          {labels.sum(shown(movement.rest), signed(movement.total), shown(movement.target))}
        </div>
      </section>
    ),
    <section key="moment" className="step">
      <h3>
        {pushed ? 4 : 2}. {labels.momentStep}
      </h3>
      <div>
        {shown(movement.moment)} · {labels.pace(shown(movement.speed), value.is_bar)}
      </div>
    </section>,
    <section key="effects" className="step">
      <h3>
        {pushed ? 5 : 3}. {labels.effectStep}
      </h3>
      {movement.effects.length === 0 && <div>{labels.noEffect}</div>}
      {movement.effects.map((effect) => (
        <div key={effect.name}>{effectLine(effect)}</div>
      ))}
      {movement.effects.length > 0 && <div>{labels.withEffects(shown(value.value))}</div>}
    </section>,
  ];

  return (
    <>
      <div>
        {labels.valueOf(value.name, view.name)}, {labels.day(today)}
      </div>
      <div className="big">{shown(value.value)}</div>
      {steps}
      {value.limited && <p>{labels.limited(shown(value.min), shown(value.max))}</p>}
    </>
  );
}
