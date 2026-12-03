<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import { sourceLabel } from '../lib/format';
    import type { Channel } from '../types/index';

    let { channel }: { channel: Channel } = $props();
</script>

<article
    class="group overflow-hidden rounded-xl border border-zinc-200 bg-white shadow-sm transition hover:shadow-md dark:border-zinc-800 dark:bg-zinc-900"
>
    <Link href={`/channels/${channel.uuid}`} class="flex items-center gap-3 p-4">
        {#if channel.thumbnail_url}
            <img
                src={channel.thumbnail_url}
                alt=""
                loading="lazy"
                class="h-12 w-12 shrink-0 rounded-full object-cover"
            />
        {:else}
            <div
                class="flex h-12 w-12 shrink-0 items-center justify-center rounded-full bg-zinc-200 text-lg text-zinc-500 dark:bg-zinc-700 dark:text-zinc-300"
            >
                {channel.title.charAt(0)}
            </div>
        {/if}
        <div class="min-w-0">
            <h3 class="truncate text-sm font-medium group-hover:text-red-600 dark:group-hover:text-red-400">
                {channel.title}
            </h3>
            <p class="mt-0.5 text-xs text-zinc-500 dark:text-zinc-400">
                {sourceLabel(channel.source_type)}
                {#if channel.videos_count !== undefined}
                    · {channel.videos_count}
                    {channel.videos_count === 1 ? 'video' : 'videos'}
                {/if}
            </p>
        </div>
    </Link>
</article>
