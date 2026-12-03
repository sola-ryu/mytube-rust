<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import { formatDuration } from '../lib/format';
    import type { Playlist } from '../types/index';

    let { playlist }: { playlist: Playlist } = $props();

    let thumbnail = $derived(playlist.first_item?.video?.thumbnail_url ?? null);
</script>

<article
    class="group overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-sm transition hover:shadow-md dark:border-zinc-800 dark:bg-zinc-900"
>
    <Link href={`/playlists/${playlist.uuid}`} class="block">
        <div class="relative aspect-video bg-zinc-200 dark:bg-zinc-800">
            {#if thumbnail}
                <img src={thumbnail} alt="" loading="lazy" class="h-full w-full object-cover" />
            {:else}
                <div class="flex h-full w-full items-center justify-center text-3xl text-zinc-400">▤</div>
            {/if}
            {#if playlist.items_count !== undefined}
                <span
                    class="absolute right-1.5 bottom-1.5 rounded bg-black/75 px-1.5 py-0.5 text-xs font-medium text-white"
                >
                    {playlist.items_count}
                    {playlist.items_count === 1 ? 'video' : 'videos'}
                </span>
            {/if}
        </div>
    </Link>
    <div class="p-3">
        <Link
            href={`/playlists/${playlist.uuid}`}
            class="line-clamp-2 text-sm font-medium text-zinc-900 group-hover:text-red-600 dark:text-zinc-100 dark:group-hover:text-red-400"
        >
            {playlist.title}
        </Link>
        {#if playlist.duration}
            <p class="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
                {formatDuration(playlist.duration)} total
            </p>
        {/if}
    </div>
</article>
