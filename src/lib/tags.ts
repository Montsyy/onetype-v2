const TAG_CHAR = /[\p{L}\p{N}_/-]/u;
const BOUNDARY = /[\s([,;"']/u;

function codeMask(text: string): boolean[] {
  const mask = new Array<boolean>(text.length).fill(false);
  let fence: { char: string; size: number } | null = null;
  let offset = 0;
  for (const line of text.split(/(?<=\n)/)) {
    const trimmed = line.replace(/^[ \t]+/, "");
    const indent = line.length - trimmed.length;
    const marker = trimmed[0] === "`" || trimmed[0] === "~" ? trimmed[0] : null;
    let run = 0;
    while (marker && trimmed[run] === marker) run++;
    if (fence) {
      mask.fill(true, offset, offset + line.length);
      if (indent < 4 && marker === fence.char && run >= fence.size && !trimmed.slice(run).trim()) fence = null;
    } else if (indent < 4 && run >= 3) {
      fence = { char: marker!, size: run };
      mask.fill(true, offset, offset + line.length);
    } else {
      let index = 0;
      while (index < line.length) {
        if (line[index] !== "`") {
          index++;
          continue;
        }
        const open = index;
        while (line[index] === "`") index++;
        const size = index - open;
        let probe = index;
        let close = -1;
        while (probe < line.length) {
          if (line[probe] === "`") {
            const from = probe;
            while (line[probe] === "`") probe++;
            if (probe - from === size) {
              close = probe;
              break;
            }
          } else probe++;
        }
        if (close >= 0) {
          mask.fill(true, offset + open, offset + close);
          index = close;
        }
      }
    }
    offset += line.length;
  }
  return mask;
}

export function extractTags(text: string): string[] {
  const mask = codeMask(text);
  const tags: string[] = [];
  let lineStart = true;
  for (let index = 0; index < text.length; index++) {
    const ch = text[index];
    const previous = index > 0 ? text[index - 1] : "";
    const linkTarget = previous === "(" && index > 1 && text[index - 2] === "]";
    if (ch === "#" && (!previous || BOUNDARY.test(previous)) && !linkTarget && !mask[index]) {
      let end = index + 1;
      while (end < text.length) {
        const code = text.codePointAt(end) ?? 0;
        const char = String.fromCodePoint(code);
        if (!TAG_CHAR.test(char)) break;
        end += char.length;
      }
      const body = text.slice(index + 1, end).replace(/[/-]+$/, "");
      const heading = lineStart && (text[index + 1] === " " || text[index + 1] === "#");
      if (!heading && body && Array.from(body).length <= 64 && /[^0-9]/.test(body) && !body.startsWith("/")) {
        const lower = body.toLowerCase();
        if (!tags.includes(lower)) tags.push(lower);
      }
    }
    lineStart = ch === "\n" || (lineStart && (ch === " " || ch === "\t" || ch === ">"));
  }
  return tags;
}

export function tagMatches(noteTags: string[] | undefined, filter: string): boolean {
  if (!noteTags) return false;
  return noteTags.some((tag) => tag === filter || tag.startsWith(`${filter}/`));
}
