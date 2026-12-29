/** A number of the server as it is written on screen: one decimal at most, the French way. */
export function shown(value: string | number): string {
  const rounded = Number(value).toLocaleString("fr-FR", {
    maximumFractionDigits: 1,
    useGrouping: false,
    signDisplay: "negative",
  });
  return rounded.replace("-", "−");
}
