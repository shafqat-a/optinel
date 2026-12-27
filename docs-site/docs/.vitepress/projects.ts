export const optinelGitHub = "https://github.com/shafqat-a/optinel";
export const upstreamGitHub = "https://github.com/feigeCode/navop";

const source = '<a href="' + upstreamGitHub + '" target="_blank" rel="noopener noreferrer">NavOps</a>';
const project = '<a href="' + optinelGitHub + '" target="_blank" rel="noopener noreferrer">Optinel</a>';

export function forkCredit(locale: string) {
  if (locale === "/en-US") return `${project} was forked from ${source}.`;
  if (locale === "/zh-TW") return `${project} 是從 ${source} 衍生的專案。`;
  return `${project} 是从 ${source} 派生的项目。`;
}
