// Generated from crates/protocol by `just types`: do not edit.

export const PROTOCOL_VERSION = 3;

export type ClientMessage = { "type": "watch", 
/**
 * The identifier of the entity.
 */
entity: string | null, } | { "type": "set_pace", 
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
view: EntityView | null, } | { "type": "refused", 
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
profile: string, };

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
values: Array<ValueView>, };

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
 * Whether it is a bar from -100 to 100, or a plain number.
 */
is_bar: boolean, 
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
steps: Array<StepView>, };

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
place: HomeView, } | { "source": "default", 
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
