<script lang="ts">
    import ChannelCard from '../../components/ChannelCard.svelte';
    import EmptyState from '../../components/EmptyState.svelte';
    import Pagination from '../../components/Pagination.svelte';
    import PlaylistCard from '../../components/PlaylistCard.svelte';
    import VideoCard from '../../components/VideoCard.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import type { Channel, Paginator, Playlist, Video } from '../../types/index';

    let {
        videos,
        playlists,
        channels,
    }: {
        videos: Paginator<Video>;
        playlists: Paginator<Playlist>;
        channels: Paginator<Channel>;
    } = $props();
</script>

<Layout>
    <h1 class="mb-6 text-xl font-semibold">Favorites</h1>

    <section>
        <h2 class="mb-4 text-lg font-medium">Videos</h2>
        {#if videos.data.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each videos.data as video (video.uuid)}
                    <VideoCard {video} />
                {/each}
            </div>
            <Pagination links={videos.links} />
        {:else}
            <EmptyState message="No favorite videos yet." />
        {/if}
    </section>

    <section class="mt-10">
        <h2 class="mb-4 text-lg font-medium">Playlists</h2>
        {#if playlists.data.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each playlists.data as playlist (playlist.uuid)}
                    <PlaylistCard {playlist} />
                {/each}
            </div>
            <Pagination links={playlists.links} />
        {:else}
            <EmptyState message="No favorite playlists yet." />
        {/if}
    </section>

    <section class="mt-10">
        <h2 class="mb-4 text-lg font-medium">Channels</h2>
        {#if channels.data.length > 0}
            <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {#each channels.data as channel (channel.uuid)}
                    <ChannelCard {channel} />
                {/each}
            </div>
            <Pagination links={channels.links} />
        {:else}
            <EmptyState message="No favorite channels yet." />
        {/if}
    </section>
</Layout>
