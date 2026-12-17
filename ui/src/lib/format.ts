const number = new Intl.NumberFormat('es-CR', { maximumFractionDigits: 1 });

export const formatSize = (bytes: number) =>
  bytes < 1024 ? `${bytes} B` : bytes < 1024 * 1024 ? `${number.format(bytes / 1024)} KB` : `${number.format(bytes / 1048576)} MB`;

export const formatTime = (ms: number) => (ms < 1000 ? `${ms} ms` : `${number.format(ms / 1000)} s`);

export const statusTone = (status: number) => (status < 300 ? 'ok' : status < 400 ? 'info' : status < 500 ? 'warn' : 'bad');

export const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;
