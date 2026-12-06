import type { ActivityEvent, LogLevel } from './types';

export type LevelFilter = 'all' | LogLevel;

export const LEVEL_FILTERS: { id: LevelFilter; label: string }[] = [
  { id: 'all', label: 'All' },
  { id: 'info', label: 'Info' },
  { id: 'warning', label: 'Warning' },
  { id: 'error', label: 'Error' },
];

export function filterActivity(
  events: ActivityEvent[],
  query: string,
  level: LevelFilter,
): ActivityEvent[] {
  const needle = query.trim().toLowerCase();
  return events.filter((event) => {
    if (level !== 'all' && event.level !== level) return false;
    if (!needle) return true;
    return (
      event.message.toLowerCase().includes(needle) ||
      (event.serverName ?? '').toLowerCase().includes(needle)
    );
  });
}
