import { ReadyState } from 'react-use-websocket';

export const MAX_LOG_LINES = 50;
export const MAX_CHART_POINTS = 20;

export interface StatsMessage {
  type: string;
  pps: number;
  memory_saturation: number;
  buffer_count: number;
}

export interface LogEntry {
  id: number;
  text: string;
  isAlert?: boolean;
}

export interface ChartDataPoint {
  time: string;
  pps: number;
}

const CONNECTION_LABELS: Record<ReadyState, string> = {
  [ReadyState.CONNECTING]: 'CONNECTING',
  [ReadyState.OPEN]: 'ONLINE',
  [ReadyState.CLOSING]: 'CLOSING',
  [ReadyState.CLOSED]: 'OFFLINE',
  [ReadyState.UNINSTANTIATED]: 'UNINSTANTIATED',
};

export function connectionStatusLabel(readyState: ReadyState): string {
  return CONNECTION_LABELS[readyState];
}

export function appendLog(logs: LogEntry[], entry: LogEntry, max = MAX_LOG_LINES): LogEntry[] {
  return [...logs, entry].slice(-max);
}

export function pushChartPoint(
  points: ChartDataPoint[],
  point: ChartDataPoint,
  max = MAX_CHART_POINTS,
): ChartDataPoint[] {
  const next = [...points, point];
  if (next.length > max) next.shift();
  return next;
}

/** How many map cells to flash for a packets-per-second sample. */
export function activeCellCount(pps: number): number {
  if (pps <= 0) return 0;
  return Math.min(10, Math.ceil(pps / 100));
}

export function isAlertMessage(text: string): boolean {
  return text.includes('[ERROR]') || text.includes('[ALERT]');
}

export function apiHost(envValue: string | undefined, fallback = '127.0.0.1'): string {
  const trimmed = envValue?.trim();
  return trimmed ? trimmed : fallback;
}

export function websocketUrl(host: string, port = 8081): string {
  return `ws://${host}:${port}/ws`;
}
