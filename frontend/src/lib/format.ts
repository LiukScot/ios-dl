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

/** A duration in seconds, as minutes, hours and minutes, or days and hours. */
export function duration(seconds: number): string {
  const minutes = Math.max(1, Math.round(seconds / 60));
  if (minutes < 60) {
    return new Intl.NumberFormat(locale, { style: 'unit', unit: 'minute', unitDisplay: 'short' }).format(minutes);
  }
  const hours = Math.floor(minutes / 60);
  if (hours >= 24) {
    const days = new Intl.NumberFormat(locale, { style: 'unit', unit: 'day', unitDisplay: 'long' }).format(Math.floor(hours / 24));
    if (hours % 24 === 0) return days;
    return `${days} ${new Intl.NumberFormat(locale, { style: 'unit', unit: 'hour', unitDisplay: 'short' }).format(hours % 24)}`;
  }
  const hour = new Intl.NumberFormat(locale, { style: 'unit', unit: 'hour', unitDisplay: 'narrow' }).format(hours);
  const rest = new Intl.NumberFormat(locale, { style: 'unit', unit: 'minute', unitDisplay: 'narrow' }).format(minutes % 60);
  return `${hour} ${rest}`;
}

/** A position in a video: `4:05`, or `1:04:05` from one hour. */
export function clock(seconds: number): string {
  const whole = Math.floor(seconds);
  const two = (value: number) => String(value).padStart(2, '0');
  const minutes = Math.floor(whole / 60) % 60;
  const hours = Math.floor(whole / 3600);
  return hours > 0 ? `${hours}:${two(minutes)}:${two(whole % 60)}` : `${minutes}:${two(whole % 60)}`;
}

/** Uploaded bytes per downloaded byte. */
export function ratio(value: number): string {
  return new Intl.NumberFormat(locale, { minimumFractionDigits: 1, maximumFractionDigits: 2 }).format(value);
}

/** A number as a user types it in a field: no thousands separators. */
export function fieldNumber(value: number): string {
  return new Intl.NumberFormat(locale, { useGrouping: false, maximumFractionDigits: 3 }).format(value);
}

export function percentage(value: number): string {
  return new Intl.NumberFormat(locale, { style: 'percent' }).format(value / 100);
}

/** The time of day of a Unix time, in the browser's timezone. */
export function time(unix: number): string {
  return new Intl.DateTimeFormat(locale, { hour: '2-digit', minute: '2-digit' }).format(unix * 1000);
}

export function date(unix: number): string {
  return new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(unix * 1000);
}

/** The time of a Unix time from today, the date of an older one. */
export function when(unix: number, now = new Date()): string {
  return isToday(unix, now) ? time(unix) : date(unix);
}

export function isToday(unix: number, now = new Date()): boolean {
  return new Date(unix * 1000).toDateString() === now.toDateString();
}
