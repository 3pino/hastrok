/** Paths inside the saving folder, with `/`; '' is the saving folder itself. */

export const parentOf = (path: string): string => path.slice(0, Math.max(0, path.lastIndexOf('/')));

export const nameOf = (path: string): string => path.slice(path.lastIndexOf('/') + 1);

/** How many folders down `path` is. */
export const depthOf = (path: string): number => (path === '' ? 0 : path.split('/').length);

/** Whether `path` is `folder` or inside it. */
export const isWithin = (path: string, folder: string): boolean =>
  folder === '' || path === folder || path.startsWith(`${folder}/`);

/** The folders directly in `parent`, out of all of them. */
export const childrenOf = (folders: string[], parent: string): string[] =>
  folders.filter((each) => each !== '' && parentOf(each) === parent);

/** Whether something at `path` can be moved into `folder`: not where it is already, nor into itself. */
export const canMoveInto = (path: string, folder: string): boolean =>
  folder !== parentOf(path) && !(folder !== '' && isWithin(folder, path));

/** A date and a time, as a file name can hold them on every system. */
export function memoName(d = new Date()): string {
  const two = (n: number) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())} ${two(d.getHours())}${two(d.getMinutes())}${two(d.getSeconds())}`;
}
