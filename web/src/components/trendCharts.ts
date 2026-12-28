import { graphic } from 'echarts/core';
import type { EChartsOption } from 'echarts';
import dayjs from 'dayjs';
import { formatBytes } from '../utils/format';
import type { HistoryPoint } from '../api/types';

/** 首页与监控页共用的一套趋势图样式/口径，保证两页一致 */

export const C_CPU = '#3370ff';
export const C_MEM = '#2ea121';
export const C_LOAD = ['#fa8c16', '#ffa940', '#ffd591'];
export const C_RX = '#13c2c2';
export const C_TX = '#722ed1';

const AXIS_LABEL = { color: '#8a919f', fontSize: 11 };
const AXIS_LINE = { lineStyle: { color: '#e5e6eb' } };
const SPLIT_LINE = { lineStyle: { color: '#f2f3f5', type: 'dashed' as const } };
export const TREND_GRID = { left: 44, right: 14, top: 28, bottom: 24 };

function areaFill(color: string) {
  return {
    color: new graphic.LinearGradient(0, 0, 0, 1, [
      { offset: 0, color: `${color}4d` },
      { offset: 1, color: `${color}05` },
    ]),
  };
}

export function trendTimeAxis(range: string) {
  return {
    type: 'time' as const,
    axisTick: { show: false },
    axisLine: AXIS_LINE,
    axisLabel: {
      ...AXIS_LABEL,
      hideOverlap: true,
      formatter: (value: number) =>
        dayjs(value).format(range === '24h' || range === '7d' ? 'MM-DD HH:mm' : 'HH:mm'),
    },
  };
}

function percentY() {
  return {
    type: 'value' as const,
    min: 0,
    max: 100,
    axisLabel: { ...AXIS_LABEL, formatter: '{value}%' },
    axisLine: AXIS_LINE,
    axisTick: { show: false },
    splitLine: SPLIT_LINE,
  };
}

function autoY() {
  return {
    type: 'value' as const,
    min: 0,
    axisLabel: AXIS_LABEL,
    axisLine: AXIS_LINE,
    axisTick: { show: false },
    splitLine: SPLIT_LINE,
  };
}

function line(name: string, data: [number, number][], color: string, withArea: boolean) {
  return {
    name,
    type: 'line' as const,
    smooth: true,
    showSymbol: false,
    symbol: 'circle',
    symbolSize: 6,
    lineStyle: { width: 2, color },
    itemStyle: { color },
    areaStyle: withArea ? areaFill(color) : undefined,
    emphasis: { focus: 'series' as const },
    data,
  };
}

const LEGEND = {
  top: 0,
  right: 0,
  icon: 'roundRect',
  itemWidth: 10,
  itemHeight: 3,
  textStyle: { color: '#646a73', fontSize: 11 },
};

/** CPU：多核累计口径（整机使用率 × 核数），可超 100% */
export function cpuTrendOption(pts: HistoryPoint[], cores: number, range: string): EChartsOption {
  return {
    tooltip: { trigger: 'axis', valueFormatter: (v) => `${Number(v).toFixed(1)}%` },
    grid: TREND_GRID,
    xAxis: trendTimeAxis(range),
    yAxis: autoY(),
    series: [
      line('CPU 使用率', pts.map((p) => [p.ts * 1000, +(p.cpu * cores).toFixed(1)]), C_CPU, true),
    ],
  };
}

export function memTrendOption(pts: HistoryPoint[], range: string): EChartsOption {
  return {
    tooltip: {
      trigger: 'axis',
      formatter: (params: unknown) => {
        const list = params as { value: [number, number] }[];
        if (!list?.length) return '';
        const [ts, percent] = list[0].value;
        const point = pts.find((p) => p.ts * 1000 === ts);
        const used = point ? formatBytes(point.memUsed) : '-';
        const total = point ? formatBytes(point.memTotal) : '-';
        return `${dayjs(ts).format('MM-DD HH:mm:ss')}<br/>使用率 ${percent}%<br/>${used} / ${total}`;
      },
    },
    grid: TREND_GRID,
    xAxis: trendTimeAxis(range),
    yAxis: percentY(),
    series: [
      line(
        '内存使用率',
        pts.map((p) => [
          p.ts * 1000,
          p.memTotal > 0 ? +((p.memUsed / p.memTotal) * 100).toFixed(1) : 0,
        ]),
        C_MEM,
        true,
      ),
    ],
  };
}

export function loadTrendOption(pts: HistoryPoint[], range: string): EChartsOption {
  return {
    tooltip: { trigger: 'axis' },
    legend: LEGEND,
    grid: { ...TREND_GRID, top: 30 },
    xAxis: trendTimeAxis(range),
    yAxis: autoY(),
    series: [
      line('1 分钟', pts.map((p) => [p.ts * 1000, +p.load1.toFixed(2)]), C_LOAD[0], false),
      line('5 分钟', pts.map((p) => [p.ts * 1000, +p.load5.toFixed(2)]), C_LOAD[1], false),
      line('15 分钟', pts.map((p) => [p.ts * 1000, +p.load15.toFixed(2)]), C_LOAD[2], false),
    ],
  };
}

export function netTrendOption(pts: HistoryPoint[], range: string): EChartsOption {
  return {
    tooltip: {
      trigger: 'axis',
      valueFormatter: (v) => `${formatBytes(Number(v))}/s`,
    },
    legend: LEGEND,
    grid: { ...TREND_GRID, top: 30 },
    xAxis: trendTimeAxis(range),
    yAxis: {
      type: 'value' as const,
      min: 0,
      axisLabel: { ...AXIS_LABEL, formatter: (v: number) => formatBytes(v) },
      axisLine: AXIS_LINE,
      axisTick: { show: false },
      splitLine: SPLIT_LINE,
    },
    series: [
      line('接收', pts.map((p) => [p.ts * 1000, Math.round(p.netRxRate)]), C_RX, true),
      line('发送', pts.map((p) => [p.ts * 1000, Math.round(p.netTxRate)]), C_TX, true),
    ],
  };
}
