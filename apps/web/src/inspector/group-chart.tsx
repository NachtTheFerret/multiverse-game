import type { GroupBarView } from "#src/generated/protocol";
import { labels } from "#src/labels";
import { shown } from "#src/shown";

type Props = {
  name: string;
  bar: GroupBarView;
  bounds: [string, string];
  average: string;
};

/** How many members of a group are read in each segment of one bar. */
export function GroupChart({ name, bar, bounds, average }: Props) {
  const most = Math.max(1, ...bar.segments);
  const middle = (bar.segments.length - 1) / 2;
  return (
    <section>
      <h2>{labels.spread(name)}</h2>
      <div className="spread" role="img" aria-label={labels.spreadSaid(name, bar.segments)}>
        {bar.segments.map((count, at) => (
          <span key={at - middle}>
            {labels.count(count)}
            <i style={{ height: `${(count / most) * 100}px` }} />
          </span>
        ))}
      </div>
      <div className="spread-ends">
        <span>{shown(bounds[0])}</span>
        <span>{labels.middle}</span>
        <span>{shown(bounds[1])}</span>
      </div>
      <p className="muted">{labels.average(shown(average))}</p>
    </section>
  );
}
