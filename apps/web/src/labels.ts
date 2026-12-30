/** Every text of the screens, in the language of the approved mockup. */
export const labels = {
  title: "Inspecteur du monde",
  world: (day: number) => `Monde d'essai · jour ${day}`,
  connected: "connecté",
  disconnected: "déconnecté",
  sheets: "Fiches",
  map: "Carte",
  views: "Vue",
  systems: "Systèmes",
  system: (number: number) => `Système ${number + 1}`,
  underWay: (name: string, percent: number) => `${name} · ${percent} %`,
  dates: (departs: number, arrives: number) => `Départ jour ${departs}, arrivée jour ${arrives}`,
  distance: (km: number) => `${km.toLocaleString("fr-FR")} km`,
  aboard: (count: number) => `À bord : ${count} personne${count > 1 ? "s" : ""}`,
  speed: (kmh: string) => `${Number(kmh).toLocaleString("fr-FR")} km/h en moyenne`,
  numbered: (rank: number, name: string) => `${rank} · ${name}`,
  between: (from: string | null, to: string) => (from === null ? `Vers ${to}` : `${from} → ${to}`),
  atQuay: (count: number) => `${count} à quai`,
  quayOf: (name: string) => `À quai · ${name}`,
  ships: (count: number) => `${count} vaisseau${count > 1 ? "x" : ""}`,
  enRoute: "En route",
  highlight: (name: string) => `Mettre en avant : ${name}`,
  legend: "Légende",
  legendDone: "trajet déjà fait",
  legendLeft: "reste à parcourir",
  legendArrival: "position de la destination à l'arrivée",
  zone: (danger: number, pace: number, rock: boolean, ring: boolean) => {
    if (pace === 0) return "Zone infranchissable";
    const field = rock ? (ring ? "Anneau de rochers" : "Champ de rochers") : null;
    if (danger > 0) return field ? `${field} · ${danger} %` : `Danger ${danger} % / jour`;
    return field ?? `Zone ralentissante (vitesse ${pace} %)`;
  },
  aboardThings: "À bord",
  nobodyUnderWay: "Personne n'est en route.",
  mapHint: "Clic sur un point : sa fiche dans l'inspecteur.",
  notToScale: "Carte pas à l'échelle.",
  search: "Chercher une entité…",
  noResult: (query: string) => `Aucune entité ne s'appelle « ${query} ».`,
  loading: "Chargement du monde…",
  unreachable: (day: number | null) =>
    day === null
      ? "Serveur injoignable."
      : `Serveur injoignable. Les valeurs affichées datent du jour ${day}.`,
  outdated: "Le serveur et la page ne sont pas de la même version : relance les deux.",
  retry: "Réessayer",
  profiles: "Profils",
  birth: "(naissance)",
  livesIn: "Vit chez",
  locatedIn: "Se trouve à",
  nowhere: "nulle part",
  body: "Corps",
  mind: "Esprit",
  bars: (lowest: string, highest: string) => `Barres, de ${lowest} à ${highest}`,
  why: "Pourquoi cette valeur ?",
  pickValue: "Clique une valeur pour voir d'où elle vient.",
  valueOf: (property: string, name: string) =>
    /^[aàâeéèêiîoôuûh]/i.test(name) ? `${property} d'${name}` : `${property} de ${name}`,
  firstAnswer: "On prend la première source qui répond.",
  ownStep: (name: string) => `Valeur propre à ${name}`,
  birthStep: (profile: string) => `Profil de naissance : ${profile}`,
  broughtStep: (profile: string) => `Profil qui l'apporte : ${profile}`,
  homeStep: "Là où l'entité vit",
  defaultStep: "Valeur par défaut",
  none: "aucune",
  silent: (property: string) => `ne dit rien sur « ${property} »`,
  nothing: "rien",
  homeless: "ne vit nulle part",
  remembered: "Retenu de son foyer, resté ailleurs",
  notAsked: "pas consultée",
  limited: (min: string, max: string) => `Ramenée dans les limites : ${min} à ${max}.`,
  time: "Le temps",
  paces: {
    paused: "⏸ Pause",
    fast: "1 jour/s",
    faster: "10 jours/s",
    game: "Vitesse du jeu",
  },
  step: "+1 jour",
  dayFailed:
    "Le temps s'est arrêté : un jour n'a pas pu être calculé ou enregistré. Le terminal du serveur dit pourquoi.",
  day: (day: number) => `jour ${day}`,
  shortDay: (day: number) => `j${day}`,
  curve: (property: string, days: number) => `${property} sur ${days} jour${days > 1 ? "s" : ""}`,
  target: (value: string) => `cible ${value}`,
  boundOf: (act: string, value: string, risk: boolean) =>
    risk ? `risque « ${act} » dès ${value}` : `seuil « ${act} » ${value}`,
  mark: (act: string, day: number) => `${act} j${day}`,
  journal: "Journal des faits",
  quiet: "Il ne s'est encore rien passé.",
  groupOf: (count: number) => `groupe de ${count.toLocaleString("fr-FR")}`,
  members: (count: number) => `${count.toLocaleString("fr-FR")} membre${count > 1 ? "s" : ""}`,
  count: (count: number) => count.toLocaleString("fr-FR"),
  acts: (count: number) =>
    `${count.toLocaleString("fr-FR")} passage${count > 1 ? "s" : ""} à l'acte`,
  spread: (property: string) => `${property} : combien de membres dans chaque segment`,
  spreadSaid: (property: string, counts: number[]) =>
    `${property}, membres par segment : ${counts.join(", ")}`,
  middle: "neutre",
  partialEffects: "Effets sur une part",
  ofTheGroup: (percent: string) => `${percent} % du groupe`,
  average: (value: string) => `Moyenne : ${value}`,
  split: "Scission",
  splitDue: (below: number, above: number, bound: string) =>
    `Oui, au prochain contrôle : ${below.toLocaleString("fr-FR")} sous −${bound} et ${above.toLocaleString("fr-FR")} au-dessus de +${bound}.`,
  splitNever: "Non : cette barre ne coupe pas les groupes.",
  splitFull: "Non : il y a déjà trop de groupes ici.",
  splitNobodyBelow: (bound: string) => `Non : personne n'est sous −${bound}.`,
  splitNobodyAbove: (bound: string) => `Non : personne n'est au-dessus de +${bound}.`,
  splitTooFew: (below: number, above: number, bound: string, needed: number) =>
    `Non : ${below.toLocaleString("fr-FR")} sous −${bound} et ${above.toLocaleString("fr-FR")} au-dessus de +${bound}, il en faut ${needed.toLocaleString("fr-FR")} de chaque côté.`,
  temperaments: (day: number) => `Tempéraments : repos → jour ${day}`,
  temperament: (count: number, rest: string, now: string) =>
    `${count.toLocaleString("fr-FR")} : ${rest} → ${now}`,
  bound: (property: string, value: string, atLeast: boolean, risk: boolean) =>
    risk
      ? `${property} ${atLeast ? "au-delà" : "en deçà"} de ${value}`
      : `${property} d'${atLeast ? "au moins" : "au plus"} ${value}`,
  against: (who: string) => `contre ${who}`,
  restStep: "Au repos",
  restSays: (value: string) => `${value} : sa valeur si rien ne la pousse`,
  pushStep: "Ce qui la pousse",
  targetStep: "Cible",
  momentStep: "Valeur du moment",
  moves: { up: "monte", down: "descend", still: "bouge" },
  pace: (verb: string, speed: string, most: string, isBar: boolean) =>
    isBar
      ? `elle ${verb} de ${speed} % du chemin restant par jour (${most} points au plus), de moins en moins vite loin de zéro`
      : `elle ${verb} d'au plus ${speed} par jour`,
  effectStep: "Effets",
  withEffects: (value: string) => `avec les effets : ${value}`,
  total: "Total",
  noEffect: "aucun",
  sum: (rest: string, sign: string, total: string) => `${rest} ${sign} ${total}`,
  broughtBack: (target: string) => `ramené à ${target} par ses limites`,
  one: (property: string, name: string) => `${property} · ${name}`,
  crowd: {
    contacts: (property: string, count: number) => `${property} des voisins : moyenne de ${count}`,
    container: (property: string, count: number) =>
      `${property} des occupants : moyenne de ${count}`,
  },
  level: (value: string, level: string) => `${value}, niveau ${level}`,
  averageLevel: (level: string) => `niveau moyen ${level}`,
  strength: (value: string) => `force du lien ${value}`,
  // What getting used to a push changes of it.
  usedTo: (worn: string) => `habitude ${worn}`,
  worse: (worn: string) => `aggravation ${worn}`,
  sensitivity: (factor: string, name: string, value: string) =>
    `sensibilité ${factor} (${name} ${value})`,
  // What the place lets through of what contacts push.
  place: (factor: string, place: string, name: string, value: string) =>
    `lieu ${factor} (${place} : ${name} ${value})`,
  source: (name: string, level: string) => `${name} : niveau ${level}`,
  others: (count: number) => `et ${count} autre${count > 1 ? "s" : ""}`,
  fromProfile: (profile: string) => `profil ${profile}`,
  putOn: "posé sur l'entité",
  fromPlace: (place: string): string => `lieu : ${place}`,
  and: " et ",
  cutBy: (names: string[]) => `annulé par ${names.map((name) => `« ${name} »`).join(" et ")}`,
  namedLink: (title: string, link: string) => `${title} (lien « ${link} »)`,
  effectStatus: {
    cut: "annulé par un autre",
    weaker: "plus faible qu'un autre de sa famille",
    tags_missing: "il manque un tag",
    elsewhere: "agit sur d'autres",
  },
};
