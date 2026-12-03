<script lang="ts">
    import { Link } from '@inertiajs/svelte';
    import type { Channel } from '../types/index';

    let {
        channel,
        active,
        videosCount,
        playlistsCount,
    }: {
        channel: Channel;
        active: 'about' | 'videos' | 'playlists' | 'search';
        videosCount: number;
        playlistsCount: number;
    } = $props();

    function tabClass(isActive: boolean) {
        return isActive
            ? 'border-red-600 font-medium text-zinc-900 dark:border-red-400 dark:text-white'
            : 'border-transparent text-zinc-500 hover:text-zinc-900 dark:text-zinc-400 dark:hover:text-white';
    }
</script>

<div class="mb-6">
    <div class="flex flex-wrap items-center gap-4">
        {#if channel.thumbnail_url}
            <img
                src={channel.thumbnail_url}
                alt=""
                class="h-16 w-16 rounded-full object-cover"
            />
        {:else}
            <div
                class="flex h-16 w-16 items-center justify-center rounded-full bg-zinc-200 text-2xl text-zinc-500 dark:bg-zinc-700 dark:text-zinc-300"
            >
                {channel.title.charAt(0)}
            </div>
        {/if}
        <div class="min-w-0">
            <h1 class="truncate text-xl font-semibold">{channel.title}</h1>
            <p class="mt-0.5 text-sm text-zinc-500 dark:text-zinc-400">
                {videosCount}
                {videosCount === 1 ? 'video' : 'videos'} · {playlistsCount}
                {playlistsCount === 1 ? 'playlist' : 'playlists'}
            </p>
        </div>
    </div>
    <nav class="mt-4 flex gap-5 border-b border-zinc-200 text-sm dark:border-zinc-800">
        <Link href={`/channels/${channel.uuid}`} class={`border-b-2 pb-2 ${tabClass(active === 'about')}`}>
            About
        </Link>
        <Link
            href={`/channels/${channel.uuid}/videos`}
            class={`border-b-2 pb-2 ${tabClass(active === 'videos')}`}
        >
            Videos
        </Link>
        <Link
            href={`/channels/${channel.uuid}/playlists`}
            class={`border-b-2 pb-2 ${tabClass(active === 'playlists')}`}
        >
            Playlists
        </Link>
        <Link
            href={`/channels/${channel.uuid}/search`}
            class={`border-b-2 pb-2 ${tabClass(active === 'search')}`}
        >
            Search
        </Link>
    </nav>
</div>
