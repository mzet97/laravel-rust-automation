import { Head, router, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, useState } from 'react';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import type { SharedProps } from '@/types/shared';

interface CredentialSummary {
    id: number;
    name: string;
    credential_type: string;
    current_version: number;
    revoked_at: string | null;
}

interface CredentialsProps {
    credentials: CredentialSummary[];
    canCreate: boolean;
    canRotate: boolean;
    canDelete: boolean;
}

const CREDENTIAL_TYPES = ['api_key', 'bearer_token', 'basic_auth', 'oauth2', 'database', 'custom_secret'];

export default function CredentialsIndex({ credentials, canCreate, canRotate, canDelete }: CredentialsProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'creds.title');
    const createForm = useForm({ name: '', credential_type: 'api_key', secret: '' });
    const [rotatingId, setRotatingId] = useState<number | null>(null);
    const [newSecret, setNewSecret] = useState('');

    function submitCreate(e: FormEvent) {
        e.preventDefault();
        createForm.post('/credentials', { onSuccess: () => createForm.reset() });
    }

    function submitRotate(id: number) {
        router.post(
            `/credentials/${id}/rotations`,
            { secret: newSecret },
            {
                onSuccess: () => {
                    setRotatingId(null);
                    setNewSecret('');
                },
            },
        );
    }

    return (
        <AppLayout title={title}>
            <Head title={title} />
            <p className="mb-6 text-sm text-zinc-500 dark:text-zinc-400">{translate(props.locale, 'creds.notice')}</p>

            {canCreate && (
                <section className="mb-6 rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-medium">{translate(props.locale, 'creds.create')}</h2>
                    <form onSubmit={submitCreate} className="mt-3 grid gap-3 sm:grid-cols-3">
                        <input
                            type="text"
                            required
                            placeholder="GitHub Production Token"
                            value={createForm.data.name}
                            onChange={(e) => createForm.setData('name', e.target.value)}
                            className="rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                        />
                        <select
                            aria-label="Credential type"
                            value={createForm.data.credential_type}
                            onChange={(e) => createForm.setData('credential_type', e.target.value)}
                            className="rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                        >
                            {CREDENTIAL_TYPES.map((type) => (
                                <option key={type} value={type}>
                                    {type}
                                </option>
                            ))}
                        </select>
                        <input
                            type="password"
                            required
                            placeholder="Secret value"
                            value={createForm.data.secret}
                            onChange={(e) => createForm.setData('secret', e.target.value)}
                            className="rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                        />
                        <div className="sm:col-span-3">
                            <button
                                type="submit"
                                disabled={createForm.processing}
                                className="rounded-md bg-emerald-500 px-4 py-1.5 text-xs font-medium text-zinc-950"
                            >
                                Encrypt & Save
                            </button>
                        </div>
                    </form>
                </section>
            )}

            <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                <div className="divide-y divide-zinc-200 dark:divide-zinc-800">
                    {credentials.length === 0 ? (
                        <p className="py-4 text-sm text-zinc-500">No credentials stored in this organization yet.</p>
                    ) : (
                        credentials.map((cred) => (
                            <div key={cred.id} className="py-3">
                                <div className="flex flex-wrap items-center justify-between gap-3">
                                    <div>
                                        <p className="text-sm font-medium">
                                            {cred.name}{' '}
                                            <span className="font-mono text-xs text-zinc-400">
                                                v{cred.current_version}
                                            </span>
                                        </p>
                                        <p className="text-xs text-zinc-500">
                                            {cred.credential_type} {cred.revoked_at ? '· REVOKED' : '· ACTIVE'}
                                        </p>
                                    </div>
                                    {!cred.revoked_at && (
                                        <div className="flex items-center gap-2">
                                            {canRotate && (
                                                <button
                                                    type="button"
                                                    onClick={() =>
                                                        setRotatingId(rotatingId === cred.id ? null : cred.id)
                                                    }
                                                    className="rounded-md border border-zinc-700 px-2.5 py-1 text-xs hover:border-emerald-500"
                                                >
                                                    {translate(props.locale, 'creds.rotate')}
                                                </button>
                                            )}
                                            {canDelete && (
                                                <button
                                                    type="button"
                                                    onClick={() => router.delete(`/credentials/${cred.id}`)}
                                                    className="rounded-md border border-red-500/40 px-2.5 py-1 text-xs text-red-400"
                                                >
                                                    {translate(props.locale, 'creds.revoke')}
                                                </button>
                                            )}
                                        </div>
                                    )}
                                </div>

                                {rotatingId === cred.id && (
                                    <div className="mt-3 flex gap-2">
                                        <input
                                            type="password"
                                            placeholder="New secret value"
                                            value={newSecret}
                                            onChange={(e) => setNewSecret(e.target.value)}
                                            className="flex-1 rounded-md border border-zinc-700 bg-transparent px-3 py-1 text-xs"
                                        />
                                        <button
                                            type="button"
                                            onClick={() => submitRotate(cred.id)}
                                            className="rounded-md bg-emerald-500 px-3 py-1 text-xs font-medium text-zinc-950"
                                        >
                                            Save Rotation
                                        </button>
                                    </div>
                                )}
                            </div>
                        ))
                    )}
                </div>
            </section>
        </AppLayout>
    );
}
