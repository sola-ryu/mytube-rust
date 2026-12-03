<script lang="ts">
    import { Link, useForm } from '@inertiajs/svelte';
    import Layout from '../../layouts/Layout.svelte';
    import { formatDate } from '../../lib/format';
    import type { AdminUser, ImportRun } from '../../types/index';

    let {
        video_count,
        channel_count,
        playlist_count,
        missing_count,
        runs,
        users,
    }: {
        video_count: number;
        channel_count: number;
        playlist_count: number;
        missing_count: number;
        runs: ImportRun[];
        users: AdminUser[];
    } = $props();

    type ImportTab = 'video' | 'playlist' | 'channel';
    let tab = $state<ImportTab>('video');

    const videoForm = useForm({ urls: '' });
    const playlistForm = useForm({ urls: '' });
    const channelForm = useForm({ url: '', videos: false, playlists: false });

    function submitVideo(event: SubmitEvent) {
        event.preventDefault();
        videoForm.post('/admin/videos');
    }

    function submitPlaylist(event: SubmitEvent) {
        event.preventDefault();
        playlistForm.post('/admin/playlists');
    }

    function submitChannel(event: SubmitEvent) {
        event.preventDefault();
        channelForm.post('/admin/channels');
    }

    function tabClass(active: boolean) {
        return active
            ? 'rounded-md bg-red-600 px-3 py-1.5 text-sm font-medium text-white'
            : 'rounded-md px-3 py-1.5 text-sm text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-zinc-800';
    }

    function statusClass(status: ImportRun['status']) {
        switch (status) {
            case 'done':
                return 'rounded-full bg-emerald-100 px-2 py-0.5 text-xs font-medium text-emerald-700 dark:bg-emerald-950 dark:text-emerald-300';
            case 'failed':
                return 'rounded-full bg-red-100 px-2 py-0.5 text-xs font-medium text-red-700 dark:bg-red-950 dark:text-red-300';
            case 'running':
                return 'rounded-full bg-blue-100 px-2 py-0.5 text-xs font-medium text-blue-700 dark:bg-blue-950 dark:text-blue-300';
            default:
                return 'rounded-full bg-zinc-100 px-2 py-0.5 text-xs font-medium text-zinc-600 dark:bg-zinc-800 dark:text-zinc-300';
        }
    }
</script>

<Layout>
    <div class="mb-6 flex flex-wrap items-baseline justify-between gap-2">
        <h1 class="text-xl font-semibold">Administration</h1>
        <div class="flex gap-4 text-sm">
            <Link href="/admin/missing" class="text-red-600 hover:text-red-700 dark:text-red-400 dark:hover:text-red-300">
                Missing files
            </Link>
            <Link href="/admin/queue" class="text-red-600 hover:text-red-700 dark:text-red-400 dark:hover:text-red-300">
                Queue
            </Link>
        </div>
    </div>

    <div class="mb-6 grid grid-cols-2 gap-4 lg:grid-cols-4">
        <div class="rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
            <div class="text-sm text-zinc-500 dark:text-zinc-400">Videos</div>
            <div class="text-2xl font-semibold">{video_count}</div>
        </div>
        <div class="rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
            <div class="text-sm text-zinc-500 dark:text-zinc-400">Channels</div>
            <div class="text-2xl font-semibold">{channel_count}</div>
        </div>
        <div class="rounded-xl border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
            <div class="text-sm text-zinc-500 dark:text-zinc-400">Playlists</div>
            <div class="text-2xl font-semibold">{playlist_count}</div>
        </div>
        <Link
            href="/admin/missing"
            class="rounded-xl border border-zinc-200 bg-white p-4 hover:shadow-sm dark:border-zinc-800 dark:bg-zinc-900"
        >
            <div class="text-sm text-zinc-500 dark:text-zinc-400">Missing files</div>
            <div class="text-2xl font-semibold">{missing_count}</div>
        </Link>
    </div>

    <div class="mb-6 grid grid-cols-1 gap-6 lg:grid-cols-2">
        <div class="rounded-xl border border-zinc-200 bg-white p-4 shadow-sm sm:p-6 dark:border-zinc-800 dark:bg-zinc-900">
            <div class="mb-4 flex items-center justify-between gap-2">
                <h2 class="text-sm font-semibold tracking-wide text-zinc-500 uppercase dark:text-zinc-400">Import</h2>
                <div class="flex gap-1">
                    <button type="button" onclick={() => (tab = 'video')} class={tabClass(tab === 'video')}>Video</button>
                    <button type="button" onclick={() => (tab = 'playlist')} class={tabClass(tab === 'playlist')}>Playlist</button>
                    <button type="button" onclick={() => (tab = 'channel')} class={tabClass(tab === 'channel')}>Channel</button>
                </div>
            </div>

            {#if tab === 'video'}
                <form onsubmit={submitVideo} class="flex flex-col gap-4">
                    <label class="flex flex-col gap-1 text-sm font-medium">
                        Video URLs
                        <span class="text-xs font-normal text-zinc-500 dark:text-zinc-400">
                            One URL per line. Each video is imported right away.
                        </span>
                        <textarea
                            bind:value={videoForm.urls}
                            rows="5"
                            required
                            class="rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm font-normal outline-none focus:border-red-500 focus:ring-1 focus:ring-red-500 dark:border-zinc-700 dark:bg-zinc-900"
                        ></textarea>
                        {#if videoForm.errors.urls}
                            <span class="text-xs font-normal text-red-600 dark:text-red-400">{videoForm.errors.urls}</span>
                        {/if}
                    </label>
                    <div class="text-right">
                        <button
                            type="submit"
                            disabled={videoForm.processing}
                            class="rounded-lg bg-red-600 px-4 py-2 text-sm font-medium text-white hover:bg-red-700 disabled:opacity-50"
                        >
                            Import videos
                        </button>
                    </div>
                </form>
            {:else if tab === 'playlist'}
                <form onsubmit={submitPlaylist} class="flex flex-col gap-4">
                    <label class="flex flex-col gap-1 text-sm font-medium">
                        Playlist URLs
                        <span class="text-xs font-normal text-zinc-500 dark:text-zinc-400">
                            One URL per line. Each playlist is imported in the background — watch it on the queue page.
                        </span>
                        <textarea
                            bind:value={playlistForm.urls}
                            rows="5"
                            required
                            class="rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm font-normal outline-none focus:border-red-500 focus:ring-1 focus:ring-red-500 dark:border-zinc-700 dark:bg-zinc-900"
                        ></textarea>
                        {#if playlistForm.errors.urls}
                            <span class="text-xs font-normal text-red-600 dark:text-red-400">{playlistForm.errors.urls}</span>
                        {/if}
                    </label>
                    <div class="text-right">
                        <button
                            type="submit"
                            disabled={playlistForm.processing}
                            class="rounded-lg bg-red-600 px-4 py-2 text-sm font-medium text-white hover:bg-red-700 disabled:opacity-50"
                        >
                            Import playlists
                        </button>
                    </div>
                </form>
            {:else}
                <form onsubmit={submitChannel} class="flex flex-col gap-4">
                    <label class="flex flex-col gap-1 text-sm font-medium">
                        Channel URL
                        <span class="text-xs font-normal text-zinc-500 dark:text-zinc-400">
                            Imported in the background — watch it on the queue page.
                        </span>
                        <input
                            type="text"
                            bind:value={channelForm.url}
                            required
                            class="rounded-lg border border-zinc-300 bg-white px-3 py-2 text-sm font-normal outline-none focus:border-red-500 focus:ring-1 focus:ring-red-500 dark:border-zinc-700 dark:bg-zinc-900"
                        />
                        {#if channelForm.errors.url}
                            <span class="text-xs font-normal text-red-600 dark:text-red-400">{channelForm.errors.url}</span>
                        {/if}
                    </label>
                    <label class="flex items-start gap-2 text-sm">
                        <input type="checkbox" bind:checked={channelForm.videos} class="mt-0.5" />
                        <span>
                            <span class="font-medium">Videos</span>
                            <span class="block text-xs text-zinc-500 dark:text-zinc-400">Import all videos on the channel.</span>
                        </span>
                    </label>
                    <label class="flex items-start gap-2 text-sm">
                        <input type="checkbox" bind:checked={channelForm.playlists} class="mt-0.5" />
                        <span>
                            <span class="font-medium">Playlists</span>
                            <span class="block text-xs text-zinc-500 dark:text-zinc-400">Import all playlists on the channel with their videos.</span>
                        </span>
                    </label>
                    <div class="text-right">
                        <button
                            type="submit"
                            disabled={channelForm.processing}
                            class="rounded-lg bg-red-600 px-4 py-2 text-sm font-medium text-white hover:bg-red-700 disabled:opacity-50"
                        >
                            Import channel
                        </button>
                    </div>
                </form>
            {/if}
        </div>

        <div class="rounded-xl border border-zinc-200 bg-white p-4 shadow-sm sm:p-6 dark:border-zinc-800 dark:bg-zinc-900">
            <div class="mb-4 flex items-center justify-between">
                <h2 class="text-sm font-semibold tracking-wide text-zinc-500 uppercase dark:text-zinc-400">Recent imports</h2>
                <Link href="/admin/queue" class="text-sm text-red-600 hover:text-red-700 dark:text-red-400 dark:hover:text-red-300">
                    View queue
                </Link>
            </div>
            {#if runs.length > 0}
                <ul class="flex flex-col divide-y divide-zinc-200 dark:divide-zinc-800">
                    {#each runs as run (run.id)}
                        <li class="flex items-center gap-3 py-2 text-sm">
                            <span class={statusClass(run.status)}>{run.status}</span>
                            <span class="min-w-0 flex-1 truncate" title={run.subject}>
                                {run.subject}
                            </span>
                            <span class="shrink-0 text-xs text-zinc-500 dark:text-zinc-400">{formatDate(run.created_at)}</span>
                        </li>
                    {/each}
                </ul>
            {:else}
                <p class="text-sm text-zinc-500 dark:text-zinc-400">No imports yet.</p>
            {/if}
        </div>
    </div>

    <div class="rounded-xl border border-zinc-200 bg-white p-4 shadow-sm sm:p-6 dark:border-zinc-800 dark:bg-zinc-900">
        <h2 class="mb-4 text-sm font-semibold tracking-wide text-zinc-500 uppercase dark:text-zinc-400">Users</h2>
        {#if users.length > 0}
            <div class="overflow-x-auto">
                <table class="w-full text-left text-sm">
                    <thead>
                        <tr class="border-b border-zinc-200 text-xs text-zinc-500 uppercase dark:border-zinc-800 dark:text-zinc-400">
                            <th class="py-2 pr-4 font-medium">Name</th>
                            <th class="py-2 pr-4 font-medium">Email</th>
                            <th class="py-2 pr-4 font-medium">Role</th>
                            <th class="py-2 font-medium">Created</th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {#each users as user (user.id)}
                            <tr>
                                <td class="py-2 pr-4 font-medium">{user.name}</td>
                                <td class="py-2 pr-4">{user.email}</td>
                                <td class="py-2 pr-4">
                                    {#if user.role === 'admin'}
                                        <span class="rounded-full bg-red-100 px-2 py-0.5 text-xs font-medium text-red-700 dark:bg-red-950 dark:text-red-300">admin</span>
                                    {:else}
                                        <span class="text-zinc-500 dark:text-zinc-400">{user.role}</span>
                                    {/if}
                                </td>
                                <td class="py-2 text-zinc-500 dark:text-zinc-400">{formatDate(user.created_at)}</td>
                            </tr>
                        {/each}
                    </tbody>
                </table>
            </div>
            <p class="mt-4 text-xs text-zinc-500 dark:text-zinc-400">
                Users are created from the command line with <code class="rounded bg-zinc-100 px-1 py-0.5 dark:bg-zinc-800">user:add</code> — there is no registration page.
            </p>
        {:else}
            <p class="text-sm text-zinc-500 dark:text-zinc-400">No users yet.</p>
        {/if}
    </div>
</Layout>
