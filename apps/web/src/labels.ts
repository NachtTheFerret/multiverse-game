/** Every text of the screens, in the language of the approved mockup. */
export const labels = {
  title: "Inspecteur du monde",
  world: (day: number) => `Monde d'essai · jour ${day}`,
  connected: "connecté · lecture seule",
  disconnected: "déconnecté",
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
  bars: "Barres, de −100 à 100",
  why: "Pourquoi cette valeur ?",
  pickValue: "Clique une valeur pour voir d'où elle vient.",
  valueOf: (property: string, name: string) =>
    /^[aàâeéèêiîoôuûh]/i.test(name) ? `${property} d'${name}` : `${property} de ${name}`,
  firstAnswer: "On prend la première source qui répond.",
  ownStep: (name: string) => `Valeur propre à ${name}`,
  birthStep: (profile: string) => `Profil de naissance : ${profile}`,
  homeStep: "Là où l'entité vit",
  defaultStep: "Valeur par défaut",
  none: "aucune",
  silent: (property: string) => `ne dit rien sur « ${property} »`,
  nothing: "rien",
  homeless: "ne vit nulle part",
  notAsked: "pas consultée",
  limited: (min: string, max: string) => `Ramenée dans les limites : ${min} à ${max}.`,
};
