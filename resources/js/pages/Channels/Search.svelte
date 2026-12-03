<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import ChannelTabs from '../../components/ChannelTabs.svelte';
    import EmptyState from '../../components/EmptyState.svelte';
    import Pagination from '../../components/Pagination.svelte';
    import PlaylistCard from '../../components/PlaylistCard.svelte';
    import VideoCard from '../../components/VideoCard.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import type { Channel, Paginator, Playlist, Video } from '../../types/index';

    let {
        channel,
        videos,
        playlists,
        channelQ,
        videos_count,
        playlists_count,
        is_favorite,
    }: {
        channel: Channel;
        videos: Paginator<Video>;
        playlists: Playlist[];
        channelQ: string;
        videos_count: number;
        playlists_count: number;
        is_favorite: boolean;
    } = $props();

    function onSearch(event: SubmitEvent) {
        event.preventDefault();
        const form = event.target as HTMLFormElement;
        const q = new FormData(form).get('q') as string;
        router.get(`/channels/${channel.uuid}/search`, q ? { q } : {}, { preserveState: true });
    }
</script>

<Layout>
    <ChannelTabs {channel} active="search" videosCount={videos_count} playlistsCount={playlists_count} />

    <form onsubmit={onSearch} class="mb-6">
        <input
            type="search"
            name="q"
            value={channelQ}
            placeholder="Search this channel…"
            aria-label="Search this channel"
            class="w-full max-w-md rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm outline-none placeholder:text-zinc-400 focus:border-red-500 focus:ring-1 focus:ring-red-500 dark:border-zinc-700 dark:bg-zinc-900 dark:text-zinc-100"
        />
    </form>

    <h2 class="mb-4 text-lg font-medium">Videos</h2>
    {#if videos.data.length > 0}
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {#each videos.data as video (video.uuid)}
                <VideoCard {video} />
            {/each}
        </div>
        <Pagination links={videos.links} />
    {:else}
        <EmptyState message="No available videos" />
    {/if}

    <h2 class="mt-10 mb-4 text-lg font-medium">Playlists</h2>
    {#if playlists.length > 0}
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {#each playlists as playlist (playlist.uuid)}
                <PlaylistCard {playlist} />
            {/each}
        </div>
    {:else}
        <EmptyState message="No available playlists" />
    {/if}
</Layout>
