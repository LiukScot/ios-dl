import { locale } from './i18n';

const UNITS = ['byte', 'kilobyte', 'megabyte', 'gigabyte', 'terabyte'] as const;

/** A size in bytes, in the largest unit that keeps it at 1 or more. */
export function bytes(value: number): string {
  let unit = 0;
  let size = value;
  while (size >= 1000 && unit < UNITS.length - 1) {
    size /= 1000;
    unit += 1;
  }
  return new Intl.NumberFormat(locale, {
    style: 'unit',
    unit: UNITS[unit],
    unitDisplay: 'short',
    maximumFractionDigits: unit === 0 ? 0 : 1
  }).format(size);
}

export function speed(value: number): string {
  return `${bytes(value)}/s`;
}

/** A duration in seconds, as minutes or hours and minutes. */
export function duration(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 60) {
    return new Intl.NumberFormat(locale, { style: 'unit', unit: 'minute', unitDisplay: 'short' }).format(minutes);
  }
  const hours = Math.floor(minutes / 60);
  const hour = new Intl.NumberFormat(locale, { style: 'unit', unit: 'hour', unitDisplay: 'narrow' }).format(hours);
  const rest = new Intl.NumberFormat(locale, { style: 'unit', unit: 'minute', unitDisplay: 'narrow' }).format(minutes % 60);
  return `${hour} ${rest}`;
}

/** The time of day of a Unix time, in the browser's timezone. */
export function time(unix: number): string {
  return new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' }).format(unix * 1000);
}

export function date(unix: number): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(unix * 1000);
}

export function isToday(unix: number, now = new Date()): boolean {
  return new Date(unix * 1000).toDateString() === now.toDateString();
}
