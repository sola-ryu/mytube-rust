<script lang="ts">
    import ChannelTabs from '../../components/ChannelTabs.svelte';
    import EmptyState from '../../components/EmptyState.svelte';
    import Pagination from '../../components/Pagination.svelte';
    import VideoCard from '../../components/VideoCard.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import type { Channel, Paginator, Video } from '../../types/index';

    let {
        channel,
        videos,
        videos_count,
        playlists_count,
        is_favorite,
    }: {
        channel: Channel;
        videos: Paginator<Video>;
        videos_count: number;
        playlists_count: number;
        is_favorite: boolean;
    } = $props();
</script>

<Layout>
    <ChannelTabs {channel} active="videos" videosCount={videos_count} playlistsCount={playlists_count} />

    {#if videos.data.length > 0}
        <div class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
            {#each videos.data as video (video.uuid)}
                <VideoCard {video} />
            {/each}
        </div>
        <Pagination links={videos.links} />
    {:else}
        <EmptyState message="No videos from this channel yet." />
    {/if}
</Layout>
