import type { EntityView, ValueView } from "#src/generated/protocol";
import { labels } from "#src/labels";
import { shown } from "#src/shown";

import { effectLine, effectSum, pushLines, signed, targetSum } from "./movement";
import { reasonBoxes } from "./reasons";
import { splitSays } from "./split";

type Props = { view: EntityView; value: ValueView; today: number };

/** Why a value is what it is: at rest, what pushes it, where to, and what the effects add. */
export function Reasons({ view, value, today }: Props) {
  const { movement } = value;
  const pushed = movement.pushes.length > 0;
  const gap = Number(movement.target) - Number(movement.moment);
  const way = gap > 0 ? "up" : gap < 0 ? "down" : "still";
  const effects = value.is_bar ? null : effectSum(movement.effects, movement.moment, value.value);
  const bar = view.group?.bars.find((each) => each.property === value.property);
  const temperaments = bar?.temperaments ?? [];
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
        {pushLines(movement.pushes).map((line, at) => {
          return (
            <div key={`${at} ${line.title}`} className="push">
              <span>{line.title}</span>
              <b className={line.amount.startsWith("−") ? "down" : undefined}>{line.amount}</b>
              <small>{line.detail}</small>
              {line.sources.length > 0 && (
                <ul>
                  {line.sources.map((source, place) => (
                    <li key={`${place} ${source}`}>{source}</li>
                  ))}
                  {line.others > 0 && <li>{labels.others(line.others)}</li>}
                </ul>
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
        <div>{targetSum(movement.rest, movement.total, movement.target)}</div>
      </section>
    ),
    <section key="moment" className="step">
      <h3>
        {pushed ? 4 : 2}. {labels.momentStep}
      </h3>
      <div>
        {shown(movement.moment)} ·{" "}
        {labels.pace(labels.moves[way], shown(movement.speed), shown(movement.most), value.is_bar)}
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
      {movement.effects.length > 0 && (
        <div>{effects ?? labels.withEffects(shown(value.value))}</div>
      )}
    </section>,
  ];

  return (
    <>
      <div>
        {labels.valueOf(value.name, view.name)}, {labels.day(today)}
      </div>
      <div className="big">{shown(value.value)}</div>
      {temperaments.length > 0 && (
        <section className="step">
          <h3>{labels.temperaments(today)}</h3>
          {temperaments.map((each) => (
            <div key={`${each.rest} ${each.count} ${each.now}`}>
              {labels.temperament(each.count, shown(each.rest), shown(each.now))}
            </div>
          ))}
        </section>
      )}
      {steps}
      {bar?.split && (
        <section className="step">
          <h3>{labels.split}</h3>
          <div>{splitSays(bar.split)}</div>
        </section>
      )}
      {value.limited && <p>{labels.limited(shown(value.min), shown(value.max))}</p>}
    </>
  );
}
