// Generated from crates/protocol by `just types`: do not edit.

export const PROTOCOL_VERSION = 18;

export type ClientMessage = { "type": "watch", 
/**
 * The identifier of the entity.
 */
entity: string | null, 
/**
 * The system whose map to show too.
 */
map: number | null, } | { "type": "set_pace", 
/**
 * The pace.
 */
pace: Pace, } | { "type": "step" };

export type RefusalCode = "invalid_message" | "unknown_entity" | "day_failed";

export type Pace = "paused" | "fast" | "faster" | "game";

export type ServerMessage = { "type": "hello", 
/**
 * The version of these messages.
 */
protocol: number, 
/**
 * The day of the world, counted from 1.
 */
day: number, } | { "type": "snapshot", 
/**
 * The day of the world, counted from 1.
 */
day: number, 
/**
 * How fast time goes.
 */
pace: Pace, 
/**
 * Every entity, by identifier.
 */
entities: Array<EntitySummary>, 
/**
 * The watched entity.
 */
view: EntityView | null, 
/**
 * The map asked for.
 */
map: MapView | null, } | { "type": "refused", 
/**
 * Why.
 */
code: RefusalCode, };

export type EntitySummary = { 
/**
 * Its identifier.
 */
id: string, 
/**
 * Its name, or its identifier if it has none.
 */
name: string, 
/**
 * The type of its birth profile.
 */
kind: string, 
/**
 * Its birth profile.
 */
profile: string, 
/**
 * How many it stands for, if it is a group.
 */
headcount: number | null, };

export type EntityView = { 
/**
 * Its identifier.
 */
id: string, 
/**
 * Its name.
 */
name: string, 
/**
 * Its birth profile.
 */
birth_profile: string, 
/**
 * The profiles it gained since.
 */
added_profiles: Array<string>, 
/**
 * Its tags.
 */
tags: Array<string>, 
/**
 * Where it lives, from the nearest outwards.
 */
lives_in: Array<Link>, 
/**
 * Where it is.
 */
located_in: Link | null, 
/**
 * Every property with its reasons.
 */
values: Array<ValueView>, 
/**
 * What happened lately around it, the newest first.
 */
facts: Array<FactView>, 
/**
 * Everything it did that is still known, the newest first: the marks on its curves.
 */
marks: Array<FactView>, 
/**
 * How its members differ, if it is a group.
 */
group: GroupView | null, };

export type GroupView = { 
/**
 * How many members it has.
 */
members: number, 
/**
 * Its bars.
 */
bars: Array<GroupBarView>, 
/**
 * The effects only a part of it has.
 */
partial_effects: Array<PartialEffectView>, };

export type GroupBarView = { 
/**
 * The identifier of the property.
 */
property: string, 
/**
 * How many are read in each segment, from the lowest to the highest.
 */
segments: Array<number>, 
/**
 * Its temperaments, from the lowest. Empty when all its members are alike.
 */
temperaments: Array<TemperamentView>, 
/**
 * Where its members stand against a split. None in a world that never splits groups.
 */
split: SplitView | null, };

export type TemperamentView = { 
/**
 * How many they are.
 */
count: number, 
/**
 * Where they come back to.
 */
rest: string, 
/**
 * Where their bar is today.
 */
now: string, };

export type SplitView = { 
/**
 * How many members are far below.
 */
below: number, 
/**
 * How many members are far above.
 */
above: number, 
/**
 * How many it takes on each side.
 */
needed: number, 
/**
 * The value they are past, on either side.
 */
bound: string, 
/**
 * Whether their place already has as many groups as the world allows.
 */
full: boolean, 
/**
 * Whether two camps on this bar split a group at all.
 */
splits: boolean, };

export type PartialEffectView = { 
/**
 * Its name.
 */
name: string, 
/**
 * The percentage of the members who have it, to two decimals.
 */
percent: string, };

export type Link = { 
/**
 * Its identifier.
 */
id: string, 
/**
 * Its name.
 */
name: string, };

export type ValueView = { 
/**
 * The identifier of the property.
 */
property: string, 
/**
 * Its name.
 */
name: string, 
/**
 * Whether it is a bar, on both sides of zero, or a plain number.
 */
is_bar: boolean, 
/**
 * The lowest and highest any bar of this world goes, for drawing one.
 */
bar_bounds: [string, string], 
/**
 * Whether it belongs to the body rather than the mind.
 */
of_body: boolean, 
/**
 * The value, in points, within the limits below.
 */
value: string, 
/**
 * The lowest value for this entity: a source below it is raised to it.
 */
min: string, 
/**
 * The highest value for this entity: a source above it is lowered to it.
 */
max: string, 
/**
 * Whether the limits changed what the answering source said.
 */
limited: boolean, 
/**
 * The sources asked in order; the last one answered.
 */
steps: Array<StepView>, 
/**
 * How it moves from day to day.
 */
movement: MovementView, };

export type StepView = { "source": "own", 
/**
 * It, if set.
 */
value: string | null, } | { "source": "birth", 
/**
 * What each said.
 */
answers: Array<AnswerView>, } | { "source": "brought", 
/**
 * What each said.
 */
answers: Array<AnswerView>, } | { "source": "home", 
/**
 * What it said.
 */
place: HomeView, } | { "source": "remembered", 
/**
 * It.
 */
value: string, } | { "source": "default", 
/**
 * What the root profile said.
 */
answer: AnswerView, };

export type HomeView = { 
/**
 * The group or place.
 */
home: Link, 
/**
 * Its own value.
 */
own: string | null, 
/**
 * Its profiles.
 */
profiles: Array<AnswerView>, };

export type AnswerView = { 
/**
 * The profile.
 */
profile: string, 
/**
 * Its value, if it gives one.
 */
value: string | null, };

export type MovementView = { 
/**
 * The value it comes back to when nothing pushes it.
 */
rest: string, 
/**
 * Today's value before effects.
 */
moment: string, 
/**
 * The most it moves in a day.
 */
speed: string, 
/**
 * For a bar, the most points it moves in a day.
 */
most: string, 
/**
 * Where the pushes send it.
 */
target: string, 
/**
 * What pushes it.
 */
pushes: Array<PushView>, 
/**
 * The points of all the pushes together.
 */
total: string, 
/**
 * The effects on it.
 */
effects: Array<EffectView>, 
/**
 * The bounds watched on it.
 */
thresholds: Array<ThresholdView>, 
/**
 * Its past values.
 */
history: Array<PointView>, };

export type PlaceView = { 
/**
 * The place.
 */
at: Link, 
/**
 * The number of the place that says it.
 */
name: string, 
/**
 * Its value there.
 */
value: string, 
/**
 * What the push is multiplied by.
 */
factor: string, };

export type PushView = { 
/**
 * The name of the link.
 */
link: string, 
/**
 * The property read on the sources.
 */
what: string, 
/**
 * Where they are.
 */
scope: ScopeView, 
/**
 * Who, the heaviest first.
 */
sources: Array<SourceView>, 
/**
 * Their average weight.
 */
weight: string, 
/**
 * The strength of the link.
 */
strength: string, 
/**
 * How much the entity cares, when the link asks.
 */
sensitivity: SensitivityView | null, 
/**
 * How much the place lets through, when the link counts where the contacts are.
 */
place: PlaceView | null, 
/**
 * The points that count: the push, and what getting used to it changes.
 */
amount: string, 
/**
 * What getting used to it adds, or takes away; "0" for a push that does not change.
 */
worn: string, };

export type ScopeView = "itself" | "contents" | "contacts" | "container";

export type SourceView = { 
/**
 * Who.
 */
entity: Link, 
/**
 * What is read on it.
 */
value: string, 
/**
 * What that weighs: the level of a bar.
 */
weight: string, };

export type SensitivityView = { 
/**
 * The property that says it.
 */
name: string, 
/**
 * Its value.
 */
value: string, 
/**
 * What the push is multiplied by.
 */
factor: string, };

export type EffectView = { 
/**
 * Its name.
 */
name: string, 
/**
 * The profiles that give it.
 */
profiles: Array<string>, 
/**
 * Whether it is also put on the entity itself.
 */
own: boolean, 
/**
 * The places it comes from, for one that reaches those there or living there.
 */
places: Array<string>, 
/**
 * The points added.
 */
add: string, 
/**
 * The percentage added.
 */
percent: string, 
/**
 * Whether it counts.
 */
status: EffectStatusView, 
/**
 * The effects that cancel it, when it is cut.
 */
cut_by: Array<string>, };

export type EffectStatusView = "counted" | "cut" | "weaker" | "tags_missing" | "elsewhere";

export type ThresholdView = { 
/**
 * The property watched.
 */
property: string, 
/**
 * The act it helps to set off.
 */
act: string, 
/**
 * Whether the value must be at least the bound, rather than at most.
 */
at_least: boolean, 
/**
 * Whether the act only gets likelier past the bound, rather than happening there.
 */
risk: boolean, 
/**
 * The bound.
 */
value: string, };

export type FactView = { 
/**
 * Its day.
 */
day: number, 
/**
 * What was done.
 */
act: string, 
/**
 * By whom.
 */
actor: Link, 
/**
 * Who it was aimed at.
 */
against: Link | null, 
/**
 * The bounds its trigger watches on the actor.
 */
because: Array<ThresholdView>, 
/**
 * For a group, how many of its members did it, over the days the fact tells.
 */
members: number | null, };

export type PointView = { 
/**
 * The day, counted from 1.
 */
day: number, 
/**
 * The value from that day on.
 */
value: string, };

export type MapView = { 
/**
 * The system shown.
 */
system: number, 
/**
 * Every system of the world.
 */
systems: Array<number>, 
/**
 * What stays on the map: centres, what turns around them, and the ends of the trips.
 */
bodies: Array<BodyView>, 
/**
 * Who is on the way through the system.
 */
trips: Array<TripView>, 
/**
 * The zones there on this day.
 */
zones: Array<ZoneView>, 
/**
 * The ships that stand still on or in a body.
 */
ships: Array<ShipView>, };

export type BodyView = { 
/**
 * Its identifier.
 */
id: string, 
/**
 * Its name.
 */
name: string, 
/**
 * What it turns around.
 */
around: string | null, 
/**
 * How far from it, in kilometres.
 */
radius_km: number, 
/**
 * Where it is on its way round, in thousandths of a turn.
 */
turn: number, 
/**
 * Whether it holds its position round its centre, as a station may.
 */
holds: boolean, };

export type MapPoint = { 
/**
 * The body, if the point is on or in one.
 */
body: string | null, 
/**
 * Where that body is on its way round at that date, in thousandths of a turn.
 */
turn: number, };

export type TripView = { 
/**
 * Who.
 */
traveller: Link, 
/**
 * The place left.
 */
from: Link | null, 
/**
 * The place headed to.
 */
to: Link, 
/**
 * Where it left from, on the map.
 */
start: MapPoint, 
/**
 * Where it will get to, on the map.
 */
end: MapPoint, 
/**
 * The day it left, counted from 1.
 */
departs_day: number, 
/**
 * The day it gets there.
 */
arrives_day: number, 
/**
 * How much of its time has gone by, in percent.
 */
percent: number, 
/**
 * The length of its way, in kilometres.
 */
distance_km: number, 
/**
 * The points its way goes through between its ends, when it is not a straight line.
 */
path: Array<PathPoint>, 
/**
 * Where it is, when its way is not a straight line.
 */
now: PathPoint | null, 
/**
 * Its mean speed over the whole way, in kilometres an hour, if the world says speeds.
 */
speed_kmh: string | null, 
/**
 * How many are aboard, each member of a group counted.
 */
people: number, 
/**
 * Who is aboard.
 */
aboard: Array<AboardView>, };

export type AboardView = { 
/**
 * Who.
 */
entity: Link, 
/**
 * How many it stands for, if it is a group.
 */
headcount: number | null, };

export type ZoneView = { 
/**
 * The body it is around.
 */
around: string, 
/**
 * From how far of it, in kilometres.
 */
inner_km: number, 
/**
 * Up to how far, in kilometres.
 */
outer_km: number, 
/**
 * The percent of its speed a ship keeps in it; zero lets no one through.
 */
pace: number, 
/**
 * The chance in percent, for a day spent in it, that harm is done.
 */
danger: number, 
/**
 * Whether it is a field of rocks.
 */
rock: boolean, };

export type ShipView = { 
/**
 * Which one.
 */
ship: Link, 
/**
 * The body it is on or in.
 */
at: string, };

export type PathPoint = { 
/**
 * The body it is told from.
 */
around: string, 
/**
 * How far from it, in kilometres.
 */
radius_km: number, 
/**
 * In which direction, in thousandths of a turn.
 */
turn: number, };
