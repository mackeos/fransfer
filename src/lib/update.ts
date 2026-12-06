const CACHE_KEY = 'fransfer.update-check';
const CACHE_TTL = 6 * 60 * 60 * 1000;

export interface ReleaseInfo {
  tag: string;
  name: string;
  htmlUrl: string;
  publishedAt: string;
}

interface CachedCheck {
  at: number;
  release: ReleaseInfo | null;
}

function parseVersion(value: string): number[] {
  const clean = value.trim().replace(/^v/, '');
  const core = clean.split('+')[0];
  return core
    .split('.')
    .map((part) => {
      const number = Number.parseInt(part, 10);
      return Number.isFinite(number) ? number : 0;
    });
}

/** Compares semantic versions, ignoring build metadata such as `+6`. */
export function compareVersions(a: string, b: string): number {
  const left = parseVersion(a);
  const right = parseVersion(b);
  for (let index = 0; index < 3; index += 1) {
    const delta = (left[index] ?? 0) - (right[index] ?? 0);
    if (delta !== 0) return delta;
  }
  return 0;
}

export function isNewer(latest: string, current: string): boolean {
  return compareVersions(latest, current) > 0;
}

export async function fetchLatestRelease(): Promise<ReleaseInfo | null> {
  const response = await fetch(
    'https://api.github.com/repos/mackeos/fransfer/releases/latest',
    {
      headers: { Accept: 'application/vnd.github+json' },
    },
  );
  if (!response.ok) {
    if (response.status === 403 || response.status === 429) {
      throw new Error('GitHub rate limit reached — try again later');
    }
    throw new Error(`GitHub returned ${response.status}`);
  }
  const data = (await response.json()) as {
    tag_name?: string;
    name?: string | null;
    html_url?: string;
    published_at?: string | null;
  };
  if (!data.tag_name || !data.html_url) return null;
  return {
    tag: data.tag_name,
    name: data.name || data.tag_name,
    htmlUrl: data.html_url,
    publishedAt: data.published_at || '',
  };
}

export function readCachedCheck(): CachedCheck | null {
  try {
    const raw = localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as CachedCheck;
    if (typeof parsed.at !== 'number') return null;
    return parsed;
  } catch {
    return null;
  }
}

export function writeCachedCheck(release: ReleaseInfo | null): void {
  try {
    const payload: CachedCheck = { at: Date.now(), release };
    localStorage.setItem(CACHE_KEY, JSON.stringify(payload));
  } catch {
    /* storage unavailable */
  }
}

export function cacheIsFresh(at: number): boolean {
  return Date.now() - at < CACHE_TTL;
}
