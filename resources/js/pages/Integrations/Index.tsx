import { Head, Link, usePage } from '@inertiajs/react';
import { useMemo, useState } from 'react';
import type { CredentialSummary, NodeDescriptor } from '@/automation/types';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import type { SharedProps } from '@/types/shared';

interface IntegrationsIndexProps {
    nodeCatalog: NodeDescriptor[];
    extensions: string[];
    credentials: CredentialSummary[];
    canManageCredentials: boolean;
}

export default function IntegrationsIndex({
    nodeCatalog,
    extensions,
    credentials,
    canManageCredentials,
}: IntegrationsIndexProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'integrations.title');
    const [search, setSearch] = useState('');
    const [category, setCategory] = useState('all');

    const categories = useMemo(() => {
        const set = new Set<string>();
        for (const node of nodeCatalog) set.add(node.category);
        return ['all', ...Array.from(set).sort()];
    }, [nodeCatalog]);

    const filtered = useMemo(() => {
        const q = search.trim().toLowerCase();
        return nodeCatalog.filter((node) => {
            if (category !== 'all' && node.category !== category) return false;
            if (!q) return true;
            return (
                node.id.toLowerCase().includes(q) ||
                node.name.toLowerCase().includes(q) ||
                node.description.toLowerCase().includes(q)
            );
        });
    }, [nodeCatalog, search, category]);

    return (
        <AppLayout title={title}>
            <Head title={title} />

            <div className="mb-6 grid gap-4 sm:grid-cols-3">
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="text-xs text-zinc-500">Registered Native & Connector Nodes</div>
                    <div className="mt-1 text-2xl font-semibold text-emerald-400">{nodeCatalog.length}</div>
                </div>
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="text-xs text-zinc-500">Active Vault Credentials</div>
                    <div className="mt-1 flex items-baseline justify-between">
                        <span className="text-2xl font-semibold">{credentials.length}</span>
                        {canManageCredentials && (
                            <Link href="/credentials" className="text-xs text-emerald-400 hover:underline">
                                Manage Vault →
                            </Link>
                        )}
                    </div>
                </div>
                <div className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
                    <div className="text-xs text-zinc-500">Registered Rust SDK Extensions</div>
                    <div className="mt-1 text-2xl font-semibold">{extensions.length}</div>
                    {extensions.length > 0 && (
                        <p className="mt-1 truncate font-mono text-[11px] text-zinc-400">{extensions.join(', ')}</p>
                    )}
                </div>
            </div>

            <div className="mb-4 flex flex-wrap items-center gap-3">
                <input
                    type="search"
                    placeholder="Filter integrations & nodes..."
                    value={search}
                    onChange={(e) => setSearch(e.target.value)}
                    className="w-64 rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-xs dark:border-zinc-700"
                />
                <div className="flex flex-wrap gap-1.5">
                    {categories.map((cat) => (
                        <button
                            key={cat}
                            type="button"
                            onClick={() => setCategory(cat)}
                            className={`rounded-full px-3 py-1 text-xs ${
                                category === cat
                                    ? 'bg-emerald-500 font-medium text-zinc-950'
                                    : 'border border-zinc-700 text-zinc-400 hover:border-emerald-500'
                            }`}
                        >
                            {cat}
                        </button>
                    ))}
                </div>
            </div>

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                {filtered.map((node) => (
                    <article
                        key={`${node.id}@${node.version}`}
                        className="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900"
                    >
                        <div className="flex items-center justify-between gap-2">
                            <span className="rounded bg-emerald-500/10 px-2 py-0.5 text-[11px] font-medium text-emerald-400">
                                {node.category}
                            </span>
                            <span className="font-mono text-[11px] text-zinc-500">v{node.version}</span>
                        </div>
                        <h2 className="mt-2 text-sm font-semibold">{node.name}</h2>
                        <p className="font-mono text-[11px] text-zinc-400">{node.id}</p>
                        <p className="mt-2 text-xs leading-relaxed text-zinc-400">{node.description}</p>
                        <div className="mt-3 flex flex-wrap gap-2 border-t border-zinc-800 pt-2 text-[10px] text-zinc-500">
                            <span>side-effect: {node.side_effect}</span>
                            <span>timeout: {node.default_timeout_seconds}s</span>
                            <span>ports: {node.output_ports.map((p) => p.name).join(', ')}</span>
                        </div>
                    </article>
                ))}
            </div>
        </AppLayout>
    );
}
