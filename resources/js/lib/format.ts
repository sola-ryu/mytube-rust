/** Seconds to `12:34` / `1:00:00` / `45s`, mirroring the server's format_time. */
export function formatDuration(seconds: number | null | undefined): string {
    if (seconds === null || seconds === undefined) return '';
    const hours = Math.floor(seconds / 3600);
    const minutes = Math.floor((seconds - hours * 3600) / 60);
    const secs = seconds - hours * 3600 - minutes * 60;
    if (hours > 0) return `${hours}:${String(minutes).padStart(2, '0')}:${String(secs).padStart(2, '0')}`;
    if (minutes > 0) return `${minutes}:${String(secs).padStart(2, '0')}`;
    return `${secs}s`;
}

export function formatDate(iso: string | null | undefined): string {
    if (!iso) return '';
    const date = new Date(iso);
    if (Number.isNaN(date.getTime())) return iso;
    return date.toLocaleDateString(undefined, { year: 'numeric', month: 'short', day: 'numeric' });
}

export function formatBytes(bytes: number | null | undefined): string {
    if (bytes === null || bytes === undefined) return '';
    if (bytes < 1024) return `${bytes} B`;
    const units = ['KB', 'MB', 'GB', 'TB'];
    let value = bytes / 1024;
    let unit = 0;
    while (value >= 1024 && unit < units.length - 1) {
        value /= 1024;
        unit += 1;
    }
    return `${value.toFixed(value < 10 ? 1 : 0)} ${units[unit]}`;
}

export function sourceLabel(source: string): string {
    switch (source) {
        case 'youtube':
            return 'YouTube';
        case 'twitch':
            return 'Twitch';
        case 'twitter':
            return 'Twitter';
        case 'floatplane':
            return 'Floatplane';
        default:
            return source;
    }
}
