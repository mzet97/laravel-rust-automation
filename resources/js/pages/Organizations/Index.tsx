import { Head, router, useForm, usePage } from '@inertiajs/react';
import type { FormEvent } from 'react';
import { translate } from '@/i18n/messages';
import AppLayout from '@/layouts/AppLayout';
import type { SharedProps } from '@/types/shared';

interface Member {
    id: number;
    user_id: number;
    name: string;
    email: string;
    role: string;
}

interface Invitation {
    id: number;
    email: string;
    role: string;
    expires_at: string;
}

interface OrganizationsProps {
    organization: { id: number; name: string; slug: string; role: string };
    members: Member[];
    invitations: Invitation[];
}

const ROLES = ['owner', 'administrator', 'developer', 'operator', 'viewer'];

export default function OrganizationsIndex({ members, invitations }: OrganizationsProps) {
    const { props } = usePage<SharedProps>();
    const title = translate(props.locale, 'orgs.title');
    const canManage = props.permissions.includes('members.manage');

    const createOrg = useForm({ name: '' });
    const inviteForm = useForm({ email: '', role: 'developer' });
    const acceptForm = useForm({ token: '' });

    function submitOrg(e: FormEvent) {
        e.preventDefault();
        createOrg.post('/organizations', { onSuccess: () => createOrg.reset() });
    }

    function submitInvite(e: FormEvent) {
        e.preventDefault();
        inviteForm.post('/organizations/invitations', { onSuccess: () => inviteForm.reset('email') });
    }

    function submitAccept(e: FormEvent) {
        e.preventDefault();
        acceptForm.post('/organizations/invitations/accept', { onSuccess: () => acceptForm.reset() });
    }

    return (
        <AppLayout title={title}>
            <Head title={title} />

            <div className="grid gap-6 lg:grid-cols-2">
                <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-medium">{translate(props.locale, 'orgs.create')}</h2>
                    <form onSubmit={submitOrg} className="mt-3 flex gap-2">
                        <input
                            type="text"
                            required
                            placeholder="Acme Automation"
                            value={createOrg.data.name}
                            onChange={(e) => createOrg.setData('name', e.target.value)}
                            className="flex-1 rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                        />
                        <button
                            type="submit"
                            className="rounded-md bg-emerald-500 px-3 py-1.5 text-xs font-medium text-zinc-950"
                        >
                            Create
                        </button>
                    </form>
                </section>

                <section className="rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-medium">{translate(props.locale, 'orgs.accept')}</h2>
                    <form onSubmit={submitAccept} className="mt-3 flex gap-2">
                        <input
                            type="text"
                            required
                            placeholder="Invitation token"
                            value={acceptForm.data.token}
                            onChange={(e) => acceptForm.setData('token', e.target.value)}
                            className="flex-1 rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 font-mono text-xs dark:border-zinc-700"
                        />
                        <button
                            type="submit"
                            className="rounded-md border border-emerald-500 px-3 py-1.5 text-xs font-medium text-emerald-500"
                        >
                            Join
                        </button>
                    </form>
                </section>
            </div>

            <section className="mt-6 rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                <h2 className="text-sm font-medium">Members</h2>
                <div className="mt-3 divide-y divide-zinc-200 dark:divide-zinc-800">
                    {members.map((member) => (
                        <div key={member.id} className="flex flex-wrap items-center justify-between gap-3 py-3 text-sm">
                            <div>
                                <p className="font-medium">{member.name}</p>
                                <p className="text-xs text-zinc-500">{member.email}</p>
                            </div>
                            <div className="flex items-center gap-2">
                                {canManage ? (
                                    <>
                                        <select
                                            aria-label={`Role for ${member.email}`}
                                            value={member.role}
                                            onChange={(e) =>
                                                router.patch(`/organizations/members/${member.id}`, {
                                                    role: e.target.value,
                                                })
                                            }
                                            className="rounded-md border border-zinc-300 bg-transparent px-2 py-1 text-xs dark:border-zinc-700"
                                        >
                                            {ROLES.map((role) => (
                                                <option key={role} value={role}>
                                                    {role}
                                                </option>
                                            ))}
                                        </select>
                                        <button
                                            type="button"
                                            onClick={() => router.delete(`/organizations/members/${member.id}`)}
                                            className="rounded-md border border-red-500/40 px-2 py-1 text-xs text-red-400 hover:bg-red-500/10"
                                        >
                                            Remove
                                        </button>
                                    </>
                                ) : (
                                    <span className="rounded bg-zinc-800 px-2 py-0.5 text-xs">{member.role}</span>
                                )}
                            </div>
                        </div>
                    ))}
                </div>
            </section>

            {canManage && (
                <section className="mt-6 rounded-lg border border-zinc-200 bg-white p-5 dark:border-zinc-800 dark:bg-zinc-900">
                    <h2 className="text-sm font-medium">{translate(props.locale, 'orgs.invite')}</h2>
                    <form onSubmit={submitInvite} className="mt-3 flex flex-wrap gap-2">
                        <input
                            type="email"
                            required
                            placeholder="teammate@example.com"
                            value={inviteForm.data.email}
                            onChange={(e) => inviteForm.setData('email', e.target.value)}
                            className="flex-1 rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm dark:border-zinc-700"
                        />
                        <select
                            aria-label="Invited role"
                            value={inviteForm.data.role}
                            onChange={(e) => inviteForm.setData('role', e.target.value)}
                            className="rounded-md border border-zinc-300 bg-transparent px-2 py-1.5 text-xs dark:border-zinc-700"
                        >
                            {ROLES.map((role) => (
                                <option key={role} value={role}>
                                    {role}
                                </option>
                            ))}
                        </select>
                        <button
                            type="submit"
                            className="rounded-md bg-emerald-500 px-3 py-1.5 text-xs font-medium text-zinc-950"
                        >
                            Invite
                        </button>
                    </form>
                    {invitations.length > 0 && (
                        <ul className="mt-4 space-y-1 text-xs text-zinc-400">
                            {invitations.map((inv) => (
                                <li key={inv.id}>
                                    Pending: {inv.email} ({inv.role})
                                </li>
                            ))}
                        </ul>
                    )}
                </section>
            )}
        </AppLayout>
    );
}
