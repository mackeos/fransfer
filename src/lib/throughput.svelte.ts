import type { Overview } from './types';

export interface ThroughputPoint {
  at: number;
  /** Bytes per second received by the server (uploads from clients). */
  inRate: number;
  /** Bytes per second sent by the server (downloads to clients). */
  outRate: number;
}

export interface ThroughputSeries {
  points: ThroughputPoint[];
  inRate: number;
  outRate: number;
  peakIn: number;
  peakOut: number;
}

const EMPTY: ThroughputSeries = {
  points: [],
  inRate: 0,
  outRate: 0,
  peakIn: 0,
  peakOut: 0,
};

const WINDOW = 90;

interface LastCounters {
  in: number;
  out: number;
  at: number;
}

function delta(previous: LastCounters | undefined, inNow: number, outNow: number, at: number) {
  if (!previous) {
    return { inRate: 0, outRate: 0 };
  }
  const seconds = Math.max(0.25, (at - previous.at) / 1000);
  const inRate = inNow >= previous.in ? (inNow - previous.in) / seconds : 0;
  const outRate = outNow >= previous.out ? (outNow - previous.out) / seconds : 0;
  return { inRate, outRate };
}

function push(series: ThroughputSeries, point: ThroughputPoint): ThroughputSeries {
  const points = [...series.points, point].slice(-WINDOW);
  return {
    points,
    inRate: point.inRate,
    outRate: point.outRate,
    peakIn: points.reduce((max, item) => Math.max(max, item.inRate), 0),
    peakOut: points.reduce((max, item) => Math.max(max, item.outRate), 0),
  };
}

/**
 * Turns the one-second monitor snapshots into rate samples. The backend only
 * exposes cumulative byte counters, so every sample is the difference between
 * two snapshots divided by the elapsed time.
 */
class ThroughputStore {
  global = $state<ThroughputSeries>({ ...EMPTY, points: [] });
  servers = $state<Record<string, ThroughputSeries>>({});

  private lastTotals: LastCounters | undefined;
  private lastServers = new Map<string, LastCounters>();

  ingest(overview: Overview) {
    const at = overview.generatedAt || Date.now();
    const totals = overview.totals;

    const totalDelta = delta(this.lastTotals, totals.bytesIn, totals.bytesOut, at);
    this.lastTotals = { in: totals.bytesIn, out: totals.bytesOut, at };
    this.global = push(this.global, { at, ...totalDelta });

    const seen = new Set<string>();
    for (const status of overview.servers) {
      seen.add(status.id);
      const previous = this.lastServers.get(status.id);
      const rates = delta(previous, status.bytesIn, status.bytesOut, at);
      this.lastServers.set(status.id, {
        in: status.bytesIn,
        out: status.bytesOut,
        at,
      });
      this.servers[status.id] = push(this.servers[status.id] ?? { ...EMPTY, points: [] }, {
        at,
        ...rates,
      });
    }

    for (const id of Object.keys(this.servers)) {
      if (!seen.has(id)) {
        delete this.servers[id];
        this.lastServers.delete(id);
      }
    }
  }

  series(serverId?: string | null): ThroughputSeries {
    if (serverId) return this.servers[serverId] ?? EMPTY;
    return this.global;
  }
}

export const throughput = new ThroughputStore();
