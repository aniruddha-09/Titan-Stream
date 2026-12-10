import { ReadyState } from 'react-use-websocket';
import { describe, expect, it } from 'vitest';
import {
  MAX_CHART_POINTS,
  MAX_LOG_LINES,
  activeCellCount,
  apiHost,
  appendLog,
  connectionStatusLabel,
  isAlertMessage,
  pushChartPoint,
  websocketUrl,
  type LogEntry,
} from './dashboard';

describe('connectionStatusLabel', () => {
  it('maps socket states to dashboard labels', () => {
    expect(connectionStatusLabel(ReadyState.CONNECTING)).toBe('CONNECTING');
    expect(connectionStatusLabel(ReadyState.OPEN)).toBe('ONLINE');
    expect(connectionStatusLabel(ReadyState.CLOSING)).toBe('CLOSING');
    expect(connectionStatusLabel(ReadyState.CLOSED)).toBe('OFFLINE');
    expect(connectionStatusLabel(ReadyState.UNINSTANTIATED)).toBe('UNINSTANTIATED');
  });
});

describe('appendLog', () => {
  it('keeps only the newest log lines', () => {
    const logs: LogEntry[] = [];
    let next = logs;
    for (let id = 0; id < MAX_LOG_LINES + 5; id += 1) {
      next = appendLog(next, { id, text: `line ${id}` });
    }
    expect(next).toHaveLength(MAX_LOG_LINES);
    expect(next[0].id).toBe(5);
    expect(next[next.length - 1].id).toBe(MAX_LOG_LINES + 4);
  });
});

describe('pushChartPoint', () => {
  it('keeps the newest chart points', () => {
    let points: { time: string; pps: number }[] = [];
    for (let pps = 0; pps < MAX_CHART_POINTS + 3; pps += 1) {
      points = pushChartPoint(points, { time: String(pps), pps });
    }
    expect(points).toHaveLength(MAX_CHART_POINTS);
    expect(points[0].pps).toBe(3);
    expect(points[points.length - 1].pps).toBe(MAX_CHART_POINTS + 2);
  });
});

describe('activeCellCount', () => {
  it('flashes up to ten cells from the packet rate', () => {
    expect(activeCellCount(0)).toBe(0);
    expect(activeCellCount(-5)).toBe(0);
    expect(activeCellCount(1)).toBe(1);
    expect(activeCellCount(100)).toBe(1);
    expect(activeCellCount(250)).toBe(3);
    expect(activeCellCount(5_000)).toBe(10);
  });
});

describe('message helpers', () => {
  it('flags error and alert text', () => {
    expect(isAlertMessage('[ERROR] bad query')).toBe(true);
    expect(isAlertMessage('[ALERT] disconnected')).toBe(true);
    expect(isAlertMessage('[INGEST] batch')).toBe(false);
  });

  it('builds the websocket url from the API host', () => {
    expect(apiHost(undefined)).toBe('127.0.0.1');
    expect(apiHost('  ')).toBe('127.0.0.1');
    expect(apiHost(' api.example.com ')).toBe('api.example.com');
    expect(websocketUrl('api.example.com')).toBe('ws://api.example.com:8081/ws');
  });
});
