import type { EntityView, Link, ValueView } from "#src/generated/protocol";
import { labels } from "#src/labels";
import { shown } from "#src/shown";

import { GroupChart } from "./group-chart";

type Props = {
  view: EntityView;
  property: string | null;
  onEntity: (id: string) => void;
  onValue: (property: string) => void;
};

/** One entity: its profiles, tags, places and values. */
export function EntitySheet({ view, property, onEntity, onValue }: Props) {
  const link = ({ id, name }: Link) => (
    <button type="button" key={id} className="link" onClick={() => onEntity(id)}>
      {name}
    </button>
  );
  const row = (value: ValueView) => (
    <button
      type="button"
      key={value.property}
      className={[value.is_bar ? "bar-row" : "row", value.property === property && "selected"]
        .filter(Boolean)
        .join(" ")}
      aria-pressed={value.property === property}
      onClick={() => onValue(value.property)}
    >
      <span>{value.name}</span>
      {value.is_bar && <Bar value={Number(value.value)} bounds={value.bar_bounds} />}
      <b>{shown(value.value)}</b>
    </button>
  );
  const numbers = view.values.filter((value) => !value.is_bar);
  const groups = [
    { title: labels.body, values: numbers.filter((value) => value.of_body) },
    { title: labels.mind, values: numbers.filter((value) => !value.of_body) },
  ].filter((group) => group.values.length > 0);
  const bars = view.values.filter((value) => value.is_bar);
  const { group } = view;
  // The bar picked, else the first on which the members differ.
  const spread =
    group?.bars.find((bar) => bar.property === property) ??
    group?.bars.find((bar) => bar.temperaments.length > 0) ??
    group?.bars[0];
  const spreadValue = bars.find((value) => value.property === spread?.property);

  return (
    <>
      <h1>{view.name}</h1>
      {group && <p>{labels.members(group.members)}</p>}
      {view.tags.map((tag) => (
        <span key={tag} className="tag">
          {tag}
        </span>
      ))}
      <dl>
        <dt>{labels.profiles}</dt>
        <dd>{[`${view.birth_profile} ${labels.birth}`, ...view.added_profiles].join(", ")}</dd>
        <dt>{labels.livesIn}</dt>
        <dd>
          {view.lives_in.length === 0
            ? labels.nowhere
            : view.lives_in.map((home, index) => (
                <span key={home.id}>
                  {index > 0 && " › "}
                  {link(home)}
                </span>
              ))}
        </dd>
        <dt>{labels.locatedIn}</dt>
        <dd>{view.located_in ? link(view.located_in) : labels.nowhere}</dd>
      </dl>
      <div className="groups">
        {groups.map((kind) => (
          <section key={kind.title}>
            <h2>{kind.title}</h2>
            {kind.values.map(row)}
          </section>
        ))}
      </div>
      {spread && spreadValue && (
        <GroupChart
          name={spreadValue.name}
          bar={spread}
          bounds={spreadValue.bar_bounds}
          average={spreadValue.value}
        />
      )}
      {bars[0] && <h2>{labels.bars(...written(bars[0].bar_bounds))}</h2>}
      {bars.map(row)}
      {group && group.partial_effects.length > 0 && (
        <section>
          <h2>{labels.partialEffects}</h2>
          {group.partial_effects.map((effect) => (
            <div key={effect.name} className="row">
              <span>{effect.name}</span>
              <b>{labels.ofTheGroup(shown(effect.percent))}</b>
            </div>
          ))}
        </section>
      )}
    </>
  );
}

const written = ([lowest, highest]: [string, string]): [string, string] => [
  shown(lowest),
  shown(highest),
];

// From zero, to the left below it and to the right above.
function Bar({ value, bounds }: { value: number; bounds: [string, string] }) {
  const [lowest, highest] = [Number(bounds[0]), Number(bounds[1])];
  const share = (points: number) => (points / (highest - lowest)) * 100;
  const zero = share(-lowest);
  const width = share(Math.abs(value));
  const left = value < 0 ? zero - width : zero;
  return (
    <span className="bar">
      <s style={{ left: `${zero}%` }} />
      <i style={{ left: `${left}%`, width: `${width}%` }} />
    </span>
  );
}
