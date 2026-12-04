<script lang="ts">
    import { router, usePage } from '@inertiajs/svelte';
    import type { SharedProps } from '../types/index';

    let {
        action,
        options,
        confirmTitle,
    }: {
        /** The destroy URL, e.g. `/videos/${uuid}` — flags go on as `?files=1`. */
        action: string;
        /** Checkbox options shown in the confirm step. */
        options: { key: string; label: string }[];
        confirmTitle: string;
    } = $props();

    const page = usePage<SharedProps>();
    // Admin-only: the server enforces this (require_admin middleware);
    // the button is only shown, never the enforcement.
    let isAdmin = $derived(page.props.auth?.user?.role === 'admin');

    let confirming = $state(false);
    // The options are fixed per mount (one delete form per page): the
    // checkbox state is a one-time snapshot of the prop, built in a
    // closure so svelte-check doesn't flag the prop reference.
    function buildInitialValues(): Record<string, boolean> {
        return Object.fromEntries(options.map((option) => [option.key, false]));
    }
    let values = $state(buildInitialValues());

    function destroy() {
        const params = new URLSearchParams();
        for (const [key, value] of Object.entries(values)) {
            if (value) params.set(key, '1');
        }
        const query = params.toString();
        router.delete(query ? `${action}?${query}` : action);
    }
</script>

{#if isAdmin}
    {#if confirming}
        <div
            class="rounded-xl border border-red-200 bg-red-50 p-4 text-sm dark:border-red-900 dark:bg-red-950/50"
        >
            <p class="font-medium">{confirmTitle}</p>
            {#each options as option (option.key)}
                <label class="mt-2 flex items-center gap-2">
                    <input type="checkbox" bind:checked={values[option.key]} />
                    {option.label}
                </label>
            {/each}
            <div class="mt-3 flex gap-2">
                <button
                    type="button"
                    onclick={destroy}
                    class="rounded-lg bg-red-600 px-3 py-1.5 text-sm font-medium text-white hover:bg-red-700"
                >
                    Delete
                </button>
                <button
                    type="button"
                    onclick={() => (confirming = false)}
                    class="rounded-lg border border-zinc-300 px-3 py-1.5 text-sm hover:bg-zinc-100 dark:border-zinc-700 dark:hover:bg-zinc-800"
                >
                    Cancel
                </button>
            </div>
        </div>
    {:else}
        <button
            type="button"
            onclick={() => (confirming = true)}
            class="rounded-lg border border-red-300 px-3 py-1.5 text-sm text-red-600 hover:bg-red-50 dark:border-red-800 dark:text-red-400 dark:hover:bg-red-950/50"
        >
            Delete
        </button>
    {/if}
{/if}
