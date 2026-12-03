<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import { formatDate, formatDuration } from '../lib/format';
    import type { Video } from '../types/index';

    let { video }: { video: Video } = $props();

    let hasFile = $derived((video.files_count ?? 0) > 0);
</script>

<article class="group overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-sm transition hover:shadow-md dark:border-zinc-800 dark:bg-zinc-900">
    <Link href={`/videos/${video.uuid}`} class="block">
        <div class="relative aspect-video bg-zinc-200 dark:bg-zinc-800">
            {#if video.thumbnail_url}
                <img
                    src={video.thumbnail_url}
                    alt=""
                    loading="lazy"
                    class="h-full w-full object-cover"
                />
            {:else}
                <div class="flex h-full w-full items-center justify-center text-3xl text-zinc-400">▶</div>
            {/if}
            {#if video.duration}
                <span
                    class="absolute right-1.5 bottom-1.5 rounded bg-black/75 px-1.5 py-0.5 text-xs font-medium text-white"
                >
                    {formatDuration(video.duration)}
                </span>
            {/if}
            {#if video.files_max_height}
                <span
                    class="absolute left-1.5 bottom-1.5 rounded bg-black/75 px-1.5 py-0.5 text-xs font-medium text-white"
                >
                    {video.files_max_height}p
                </span>
            {/if}
        </div>
    </Link>
    <div class="p-3">
        <Link
            href={`/videos/${video.uuid}`}
            class="line-clamp-2 text-sm font-medium text-zinc-900 group-hover:text-red-600 dark:text-zinc-100 dark:group-hover:text-red-400"
        >
            {video.title}
        </Link>
        <div class="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 text-xs text-zinc-500 dark:text-zinc-400">
            {#if video.channel}
                <Link href={`/channels/${video.channel.uuid}`} class="font-medium hover:underline">
                    {video.channel.title}
                </Link>
                <span aria-hidden="true">·</span>
            {/if}
            {#if video.published_at}
                <span>{formatDate(video.published_at)}</span>
                <span aria-hidden="true">·</span>
            {/if}
            {#if hasFile}
                <span class="inline-flex items-center gap-1 text-emerald-600 dark:text-emerald-400">
                    <span class="inline-block h-1.5 w-1.5 rounded-full bg-emerald-500"></span> Local file
                </span>
            {:else}
                <span class="inline-flex items-center gap-1 text-amber-600 dark:text-amber-400">
                    <span class="inline-block h-1.5 w-1.5 rounded-full bg-amber-500"></span> Metadata only
                </span>
            {/if}
        </div>
    </div>
</article>
