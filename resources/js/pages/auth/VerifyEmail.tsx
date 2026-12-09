import { Form, Link } from '@inertiajs/react';

import GuestLayout from '../../layouts/GuestLayout';

export default function VerifyEmail({ email }: { email: string }) {
    return (
        <GuestLayout title="Verify your email">
            <p className="mb-4 text-sm text-slate-600">
                We sent a verification link to <strong>{email}</strong>. Click it to finish setting up your account.
            </p>
            <Form action="/verify-email" method="post" className="flex items-center justify-between">
                {({ processing }) => (
                    <>
                        <button
                            disabled={processing}
                            className="rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                        >
                            Resend link
                        </button>
                        <Link href="/logout" method="post" as="button" className="text-sm text-slate-500">
                            Log out
                        </Link>
                    </>
                )}
            </Form>
        </GuestLayout>
    );
}
