<script lang="ts">
  import { app } from '../store.svelte';

  interface IconDef {
    d: string;
    fill?: boolean;
    strokeWidth?: number;
  }

  const icons: Record<string, IconDef> = {
    servers: {
      d: 'M4 5.5A1.5 1.5 0 0 1 5.5 4h13A1.5 1.5 0 0 1 20 5.5v3a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 8.5zM4 15.5A1.5 1.5 0 0 1 5.5 14h13a1.5 1.5 0 0 1 1.5 1.5v3a1.5 1.5 0 0 1-1.5 1.5h-13A1.5 1.5 0 0 1 4 18.5zM7.5 7h.01M7.5 17h.01',
    },
    activity: { d: 'M3 12h4l2.5-6 4 12 2.5-6h5' },
    settings: { d: 'M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5' },
    sliders: { d: 'M4 7h10M18 7h2M4 17h4M12 17h8M14 4v6M8 14v6' },
    plus: { d: 'M12 5v14M5 12h14' },
    play: {
      d: 'M8 5.2v13.6a.6.6 0 0 0 .9.5l10.4-6.8a.6.6 0 0 0 0-1L8.9 4.7a.6.6 0 0 0-.9.5z',
      fill: true,
    },
    stop: { d: 'M7 7h10v10H7z', fill: true },
    pause: { d: 'M8 5v14M16 5v14', strokeWidth: 2.2 },
    restart: { d: 'M20 12a8 8 0 1 1-2.4-5.7M20 4v5h-5' },
    close: { d: 'M6 6l12 12M18 6L6 18' },
    minus: { d: 'M5 12h14' },
    square: { d: 'M6 6h12v12H6z' },
    restore: {
      d: 'M8 3H5a2 2 0 0 0-2 2v3M16 3h3a2 2 0 0 1 2 2v3M8 21H5a2 2 0 0 1-2-2v-3M16 21h3a2 2 0 0 0 2-2v-3',
    },
    'chevron-left': { d: 'm15 18-6-6 6-6' },
    'chevron-right': { d: 'm9 18 6-6-6-6' },
    'chevron-down': { d: 'm6 9 6 6 6-6' },
    trash: {
      d: 'M4 7h16M9 7V5.5A1.5 1.5 0 0 1 10.5 4h3A1.5 1.5 0 0 1 15 5.5V7M6.5 7l.8 12.1A2 2 0 0 0 9.3 21h5.4a2 2 0 0 0 2-1.9L17.5 7M10 11v6M14 11v6',
    },
    edit: { d: 'M4 20h4l10.5-10.5a2.1 2.1 0 0 0-3-3L5 17zM13.5 6.5l3 3' },
    folder: {
      d: 'M3 8a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
    },
    users: {
      d: 'M16 19v-1.5a3.5 3.5 0 0 0-3.5-3.5h-5A3.5 3.5 0 0 0 4 17.5V19M9.5 11a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM21 19v-1.5a3.5 3.5 0 0 0-2.5-3.4M16 5.1a3 3 0 0 1 0 5.8',
    },
    shield: {
      d: 'M12 3l7 3v5.2c0 4.4-2.9 8.1-7 9.8-4.1-1.7-7-5.4-7-9.8V6zM9.5 12l1.8 1.8 3.5-3.5',
    },
    globe: {
      d: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18',
    },
    key: { d: 'M8 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM11 9l9 9M17 15l2 2M15 17l2 2' },
    upload: { d: 'M12 16V4M7 9l5-5 5 5M5 20h14' },
    download: { d: 'M12 4v12M7 11l5 5 5-5M5 20h14' },
    check: { d: 'm5 12 5 5L20 7' },
    alert: { d: 'M12 4 3 20h18zM12 9v5M12 17h.01' },
    info: { d: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 11v5M12 8h.01' },
    terminal: { d: 'M4 5h16v14H4zM7 9l3 3-3 3M12 15h5' },
    dots: {
      d: 'M6 12a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM12 12a1 1 0 1 0 0-2 1 1 0 0 0 0 2zM18 12a1 1 0 1 0 0-2 1 1 0 0 0 0 2z',
      fill: true,
    },
    copy: { d: 'M9 9h10v11H9zM5 15V5h10' },
    clock: { d: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 7v5l3 2' },
    database: {
      d: 'M4 6c0-1.7 3.6-3 8-3s8 1.3 8 3-3.6 3-8 3-8-1.3-8-3zM4 6v12c0 1.7 3.6 3 8 3s8-1.3 8-3V6M4 12c0 1.7 3.6 3 8 3s8-1.3 8-3',
    },
    power: { d: 'M12 3v9M18.4 6.6a9 9 0 1 1-12.8 0' },
    eye: {
      d: 'M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z',
    },
    'eye-off': {
      d: 'M3 3l18 18M10.6 6.2A9.8 9.8 0 0 1 12 6c6 0 9.5 6 9.5 6a17 17 0 0 1-3.2 3.9M6.2 7.5A17 17 0 0 0 2.5 12S6 18 12 18a9.7 9.7 0 0 0 4.2-.9M9.9 9.9a3 3 0 0 0 4.2 4.2',
    },
    lock: { d: 'M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3' },
    network: {
      d: 'M12 5a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM5 19a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM19 19a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM12 7v4M7 15l3-2M17 15l-3-2',
    },
    file: { d: 'M6 3h8l4 4v14H6zM14 3v5h4' },
    'hard-drive': { d: 'M4 6h16v12H4zM4 14h16M7 17h.01M10 17h.01' },
    search: { d: 'M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM20 20l-4-4' },
    external: {
      d: 'M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5',
    },
    refresh: { d: 'M20 11a8 8 0 1 0-2.3 5.7M20 5v6h-6' },
    zap: { d: 'M13 3 4 14h7l-1 7 9-11h-7z' },
    'arrow-right': { d: 'M5 12h14M13 6l6 6-6 6' },
    'arrow-up-right': { d: 'M7 17 17 7M8 7h9v9' },
    'circle-check': { d: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM8.5 12l2.5 2.5 4.5-5' },
    list: {
      d: 'M8 6h13M8 12h13M8 18h13M3.5 6h.01M3.5 12h.01M3.5 18h.01',
    },
    archive: { d: 'M4 5h16v4H4zM6 9v11h12V9M10 13h4' },
    cpu: {
      d: 'M7 7h10v10H7zM10 10h4v4h-4zM12 3v4M12 17v4M3 12h4M17 12h4M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2',
    },
    link: {
      d: 'M10 14a4 4 0 0 0 5.7 0l2-2a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-2 2A4 4 0 0 0 12 17.7l1-1',
    },
    sparkles: {
      d: 'M12 3l1.6 4.4L18 9l-4.4 1.6L12 15l-1.6-4.4L6 9l4.4-1.6zM19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z',
    },
    mail: { d: 'M3 6h18v12H3zM3 7l9 6 9-6' },
    wifi: {
      d: 'M2.5 8.5a15 15 0 0 1 19 0M5.5 12a10.5 10.5 0 0 1 13 0M8.5 15.5a5.5 5.5 0 0 1 7 0M12 19h.01',
    },
    github: {
      d: 'M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.58.1.79-.25.79-.55 0-.27-.01-1.17-.02-2.12-3.2.7-3.88-1.36-3.88-1.36-.52-1.33-1.28-1.68-1.28-1.68-1.05-.72.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.77 2.7 1.26 3.36.96.1-.75.4-1.26.73-1.55-2.55-.29-5.23-1.28-5.23-5.68 0-1.26.45-2.29 1.19-3.1-.12-.29-.52-1.46.11-3.05 0 0 .97-.31 3.18 1.18a11.1 11.1 0 0 1 5.79 0c2.2-1.49 3.17-1.18 3.17-1.18.63 1.59.23 2.76.12 3.05.74.81 1.18 1.84 1.18 3.1 0 4.41-2.69 5.38-5.25 5.66.41.36.78 1.05.78 2.13 0 1.54-.01 2.78-.01 3.16 0 .3.2.66.8.55A11.5 11.5 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5z',
      fill: true,
    },
    heart: {
      d: 'M12 20.5s-7.5-4.6-9.6-9.1C.7 7.6 2.9 4.5 6.2 4.5c2.2 0 3.7 1.2 4.4 2.4.7-1.2 2.2-2.4 4.4-2.4 3.3 0 5.5 3.1 3.8 6.9-2.1 4.5-9.6 9.1-9.6 9.1z',
    },
    code: { d: 'M8 6 2 12l6 6M16 6l6 6-6 6' },
    'file-text': { d: 'M6 3h8l4 4v14H6zM14 3v5h4M9 13h6M9 17h6' },
    'external-link': {
      d: 'M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5',
    },
  };

  interface Props {
    name: string;
    size?: number;
    strokeWidth?: number;
    class?: string;
  }

  let { name, size = 18, strokeWidth = 1.7, class: className = '' }: Props = $props();
  const icon = $derived(icons[name] ?? icons.info);
  const scaled = $derived(
    Math.max(1, Math.round(size * (app.settings ? app.uiScale() : 100) / 100)),
  );
</script>

<svg
  width={scaled}
  height={scaled}
  viewBox="0 0 24 24"
  fill={icon.fill ? 'currentColor' : 'none'}
  stroke={icon.fill ? 'none' : 'currentColor'}
  stroke-width={icon.strokeWidth ?? strokeWidth}
  stroke-linecap="round"
  stroke-linejoin="round"
  class={className}
  aria-hidden="true"
>
  <path d={icon.d} />
</svg>
