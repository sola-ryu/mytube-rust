<script lang="ts">
    import { router } from '@inertiajs/svelte';
    import Pagination from '../../components/Pagination.svelte';
    import Layout from '../../layouts/Layout.svelte';
    import { formatDate } from '../../lib/format';
    import type { ImportError, ImportRun, Paginator } from '../../types/index';

    let {
        runs,
        errors,
        stale_run_ids,
    }: {
        runs: Paginator<ImportRun>;
        errors: Paginator<ImportError>;
        stale_run_ids: number[];
    } = $props();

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

    function isStale(run: ImportRun) {
        return stale_run_ids.includes(run.id);
    }

    function canRetry(run: ImportRun) {
        return run.status === 'failed' || isStale(run);
    }

    function retryRun(run: ImportRun) {
        router.post(`/admin/queue/runs/${run.id}/retry`);
    }

    function retryError(error: ImportError) {
        router.post(`/admin/queue/errors/${error.uuid}/retry`);
    }

    function pruneStale() {
        if (window.confirm('Delete all stale pending runs? Queued jobs themselves are not affected.')) {
            router.post('/admin/queue/prune');
        }
    }
</script>

<Layout>
    <div class="mb-6 flex flex-wrap items-baseline justify-between gap-2">
        <h1 class="text-xl font-semibold">Queued actions</h1>
        {#if stale_run_ids.length > 0}
            <button
                type="button"
                onclick={pruneStale}
                class="rounded-lg border border-amber-300 bg-amber-50 px-3 py-1.5 text-sm font-medium text-amber-800 hover:bg-amber-100 dark:border-amber-800 dark:bg-amber-950 dark:text-amber-200 dark:hover:bg-amber-900"
            >
                Prune {stale_run_ids.length} stale {stale_run_ids.length === 1 ? 'run' : 'runs'}
            </button>
        {/if}
    </div>

    <div class="mb-8 rounded-xl border border-zinc-200 bg-white p-4 shadow-sm sm:p-6 dark:border-zinc-800 dark:bg-zinc-900">
        <h2 class="mb-4 text-sm font-semibold tracking-wide text-zinc-500 uppercase dark:text-zinc-400">Import runs</h2>
        {#if runs.data.length > 0}
            <div class="overflow-x-auto">
                <table class="w-full text-left text-sm">
                    <thead>
                        <tr class="border-b border-zinc-200 text-xs text-zinc-500 uppercase dark:border-zinc-800 dark:text-zinc-400">
                            <th class="py-2 pr-4 font-medium">Run</th>
                            <th class="py-2 pr-4 font-medium">Kind</th>
                            <th class="py-2 pr-4 font-medium">Subject</th>
                            <th class="py-2 pr-4 font-medium">Status</th>
                            <th class="py-2 pr-4 font-medium">Items</th>
                            <th class="py-2 pr-4 font-medium">Error</th>
                            <th class="py-2 pr-4 font-medium">Started</th>
                            <th class="py-2 font-medium"></th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {#each runs.data as run (run.id)}
                            <tr>
                                <td class="py-2 pr-4 text-zinc-500 dark:text-zinc-400">#{run.id}</td>
                                <td class="py-2 pr-4">{run.kind}</td>
                                <td class="max-w-64 truncate py-2 pr-4" title={run.subject}>
                                    {#if run.subject.startsWith('http')}
                                        <a href={run.subject} target="_blank" rel="noopener noreferrer" class="text-red-600 hover:text-red-700 dark:text-red-400 dark:hover:text-red-300">
                                            {run.subject}
                                        </a>
                                    {:else}
                                        {run.subject}
                                    {/if}
                                </td>
                                <td class="py-2 pr-4">
                                    <span class={statusClass(run.status)}>{run.status}</span>
                                    {#if isStale(run)}
                                        <span class="ml-1 rounded-full bg-amber-100 px-2 py-0.5 text-xs font-medium text-amber-800 dark:bg-amber-950 dark:text-amber-200">stale</span>
                                    {/if}
                                </td>
                                <td class="py-2 pr-4">{run.items_imported}</td>
                                <td class="max-w-64 truncate py-2 pr-4 text-zinc-500 dark:text-zinc-400" title={run.error ?? ''}>
                                    {run.error ?? '—'}
                                </td>
                                <td class="py-2 pr-4 whitespace-nowrap text-zinc-500 dark:text-zinc-400">{formatDate(run.created_at)}</td>
                                <td class="py-2 text-right">
                                    {#if canRetry(run)}
                                        <button
                                            type="button"
                                            onclick={() => retryRun(run)}
                                            class="rounded-lg border border-zinc-300 px-2.5 py-1 text-xs font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
                                        >
                                            Retry
                                        </button>
                                    {/if}
                                </td>
                            </tr>
                        {/each}
                    </tbody>
                </table>
            </div>
            <Pagination links={runs.links} />
        {:else}
            <p class="text-sm text-zinc-500 dark:text-zinc-400">No import runs yet.</p>
        {/if}
    </div>

    <div class="rounded-xl border border-zinc-200 bg-white p-4 shadow-sm sm:p-6 dark:border-zinc-800 dark:bg-zinc-900">
        <h2 class="mb-4 text-sm font-semibold tracking-wide text-zinc-500 uppercase dark:text-zinc-400">Import errors</h2>
        {#if errors.data.length > 0}
            <div class="overflow-x-auto">
                <table class="w-full text-left text-sm">
                    <thead>
                        <tr class="border-b border-zinc-200 text-xs text-zinc-500 uppercase dark:border-zinc-800 dark:text-zinc-400">
                            <th class="py-2 pr-4 font-medium">Source</th>
                            <th class="py-2 pr-4 font-medium">Subject</th>
                            <th class="py-2 pr-4 font-medium">Reason</th>
                            <th class="py-2 pr-4 font-medium">Recorded</th>
                            <th class="py-2 font-medium"></th>
                        </tr>
                    </thead>
                    <tbody class="divide-y divide-zinc-200 dark:divide-zinc-800">
                        {#each errors.data as error (error.uuid)}
                            <tr>
                                <td class="py-2 pr-4">{error.source_type}</td>
                                <td class="max-w-64 truncate py-2 pr-4" title={error.subject}>{error.subject}</td>
                                <td class="max-w-96 truncate py-2 pr-4 text-zinc-500 dark:text-zinc-400" title={error.reason}>{error.reason}</td>
                                <td class="py-2 pr-4 whitespace-nowrap text-zinc-500 dark:text-zinc-400">{formatDate(error.created_at)}</td>
                                <td class="py-2 text-right">
                                    <button
                                        type="button"
                                        onclick={() => retryError(error)}
                                        class="rounded-lg border border-zinc-300 px-2.5 py-1 text-xs font-medium hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
                                    >
                                        Retry
                                    </button>
                                </td>
                            </tr>
                        {/each}
                    </tbody>
                </table>
            </div>
            <Pagination links={errors.links} />
        {:else}
            <p class="text-sm text-zinc-500 dark:text-zinc-400">No import errors recorded.</p>
        {/if}
    </div>
</Layout>
