import { intlLocale, t } from "./i18n/i18n.svelte";

interface Formatters {
  relative: Intl.RelativeTimeFormat;
  dateShort: Intl.DateTimeFormat;
  dateLong: Intl.DateTimeFormat;
  dateTime: Intl.DateTimeFormat;
}

const cache = new Map<string, Formatters>();

function formatters(): Formatters {
  const locale = intlLocale();
  let entry = cache.get(locale);
  if (!entry) {
    entry = {
      relative: new Intl.RelativeTimeFormat(locale, { numeric: "auto" }),
      dateShort: new Intl.DateTimeFormat(locale, { day: "numeric", month: "short" }),
      dateLong: new Intl.DateTimeFormat(locale, { day: "numeric", month: "short", year: "numeric" }),
      dateTime: new Intl.DateTimeFormat(locale, { dateStyle: "medium", timeStyle: "short" }),
    };
    cache.set(locale, entry);
  }
  return entry;
}

export function formatModified(ms: number, now = Date.now()): string {
  if (!ms) return "";
  const { relative, dateShort, dateLong } = formatters();
  const seconds = Math.round((ms - now) / 1000);
  const abs = Math.abs(seconds);
  if (abs < 60) return t("time.justNow");
  if (abs < 3600) return relative.format(Math.round(seconds / 60), "minute");
  if (abs < 86400) return relative.format(Math.round(seconds / 3600), "hour");
  if (abs < 86400 * 7) return relative.format(Math.round(seconds / 86400), "day");
  const date = new Date(ms);
  return date.getFullYear() === new Date(now).getFullYear() ? dateShort.format(date) : dateLong.format(date);
}

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

export function formatDateTime(ms: number): string {
  return formatters().dateTime.format(new Date(ms));
}
