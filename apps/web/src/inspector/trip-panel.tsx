import type { TripView } from "#src/generated/protocol";
import { labels } from "#src/labels";

type Props = {
  trips: TripView[];
  onEntity: (id: string) => void;
};

/** Each trip under way: its ends, its dates and who is aboard. */
export function TripPanel({ trips, onEntity }: Props) {
  return (
    <aside>
      {trips.length === 0 && <p className="muted">{labels.nobodyUnderWay}</p>}
      {trips.map((trip) => (
        <section key={trip.traveller.id}>
          <h2>{trip.traveller.name}</h2>
          <div className="card">
            {trip.from && <span>{labels.from(trip.from.name)}</span>}
            <span>{labels.to(trip.to.name)}</span>
            <span>{labels.dates(trip.departs_day, trip.arrives_day)}</span>
            <small>
              {trip.speed_kmh !== null && `${labels.speed(trip.speed_kmh)} · `}
              {labels.distance(trip.distance_km)}
            </small>
          </div>
          {trip.aboard.length > 0 && (
            <div className="card">
              <b>{labels.aboard(trip.people)}</b>
              {trip.aboard.map((one) => (
                <button type="button" key={one.entity.id} onClick={() => onEntity(one.entity.id)}>
                  {one.entity.name}
                  {one.headcount !== null && ` · ${labels.groupOf(one.headcount)}`}
                </button>
              ))}
            </div>
          )}
        </section>
      ))}
      <p className="muted">{labels.mapHint}</p>
    </aside>
  );
}
