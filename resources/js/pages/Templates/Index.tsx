import { Head, router } from '@inertiajs/react';
import AppLayout from '@/layouts/AppLayout';

interface TemplateItem {
    slug: string;
    name: string;
    category: string;
    description: string;
}

interface TemplatesIndexProps {
    templates: TemplateItem[];
    canInstall: boolean;
}

export default function TemplatesIndex({ templates, canInstall }: TemplatesIndexProps) {
    return (
        <AppLayout title="Workflow Templates">
            <Head title="Workflow Templates" />
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
                {templates.map((tpl) => (
                    <article
                        key={tpl.slug}
                        className="flex flex-col justify-between rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900"
                    >
                        <div>
                            <span className="rounded bg-emerald-500/10 px-2 py-0.5 text-[11px] font-medium text-emerald-400">
                                {tpl.category}
                            </span>
                            <h2 className="mt-2 text-base font-semibold">{tpl.name}</h2>
                            <p className="mt-1 text-xs leading-relaxed text-zinc-400">{tpl.description}</p>
                        </div>
                        {canInstall && (
                            <button
                                type="button"
                                data-testid={`install-template-${tpl.slug}`}
                                onClick={() => router.post(`/templates/${tpl.slug}/install`)}
                                className="mt-4 w-full rounded-md bg-emerald-500 px-3 py-1.5 text-xs font-medium text-zinc-950 hover:bg-emerald-400"
                            >
                                Install as Draft
                            </button>
                        )}
                    </article>
                ))}
            </div>
        </AppLayout>
    );
}
