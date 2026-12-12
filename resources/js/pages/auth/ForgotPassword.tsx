import { Head, useForm } from '@inertiajs/react';
import type { FormEvent } from 'react';

export default function ForgotPassword() {
    const form = useForm({ email: '' });

    function submit(e: FormEvent) {
        e.preventDefault();
        form.post('/forgot-password');
    }

    return (
        <>
            <Head title="Forgot password" />
            <main className="mx-auto flex min-h-screen max-w-md flex-col justify-center px-6 py-12">
                <h1 className="text-2xl font-semibold">Reset your password</h1>
                <form onSubmit={submit} className="mt-6 space-y-4">
                    <div>
                        <label htmlFor="email" className="block text-sm font-medium">
                            Email
                        </label>
                        <input
                            id="email"
                            type="email"
                            required
                            value={form.data.email}
                            onChange={(e) => form.setData('email', e.target.value)}
                            className="mt-1 w-full rounded-md border border-zinc-700 bg-zinc-900 px-3 py-2 text-sm"
                        />
                        {form.errors.email && <p className="mt-1 text-xs text-red-400">{form.errors.email}</p>}
                    </div>
                    <button
                        type="submit"
                        disabled={form.processing}
                        className="w-full rounded-md bg-emerald-500 px-4 py-2 text-sm font-medium text-zinc-950 hover:bg-emerald-400 disabled:opacity-50"
                    >
                        Send reset link
                    </button>
                </form>
            </main>
        </>
    );
}
