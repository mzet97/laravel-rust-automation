import { Head, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

export default function MfaChallenge() {
    const form = useForm({ code: '' });

    function submit(e: FormEvent) {
        e.preventDefault();
        form.post('/mfa/challenge');
    }

    return (
        <>
            <Head title="MFA Verification" />
            <main className="mx-auto flex min-h-screen max-w-md flex-col justify-center px-6 py-12">
                <h1 className="text-2xl font-semibold">Verify your identity</h1>
                <p className="mt-1 text-sm text-zinc-400">
                    Enter your 6-digit authenticator code or a one-time recovery code.
                </p>
                <form onSubmit={submit} className="mt-6 space-y-4">
                    <div>
                        <label htmlFor="code" className="block text-sm font-medium">
                            Code
                        </label>
                        <input
                            id="code"
                            type="text"
                            required
                            value={form.data.code}
                            onChange={(e) => form.setData('code', e.target.value)}
                            className="mt-1 w-full rounded-md border border-zinc-700 bg-zinc-900 px-3 py-2 font-mono text-sm"
                        />
                        {form.errors.code && <p className="mt-1 text-xs text-red-400">{form.errors.code}</p>}
                    </div>
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="w-full rounded-md bg-emerald-500 px-4 py-2 text-sm font-medium text-zinc-950 hover:bg-emerald-400 disabled:opacity-50"
                    >
                        Verify
                    </button>
                </form>
            </main>
        </>
    );
}
