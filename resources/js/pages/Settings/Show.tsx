import { Form } from '@inertiajs/react';

import Field from '../../components/Field';
import AppLayout from '../../layouts/AppLayout';

interface Props {
    organization: { id: number; name: string; retention_months: number };
    canUpdate: boolean;
}

export default function Show({ organization, canUpdate }: Props) {
    return (
        <AppLayout title="Settings">
            <Form
                action="/settings"
                method="put"
                className="flex max-w-xl flex-col gap-4 rounded-lg bg-white p-6 ring-1 ring-slate-200"
            >
                {({ errors, processing }) => (
                    <>
                        <h2 className="font-semibold">Data retention</h2>
                        <Field
                            label="Delete contacts after this many months without activity"
                            name="retention_months"
                            type="number"
                            min={1}
                            max={120}
                            defaultValue={organization.retention_months}
                            readOnly={!canUpdate}
                            hint="Checked every night at 03:00. Suppression entries are always kept, so opted-out people stay blocked."
                            error={errors.retention_months}
                        />
                        {canUpdate && (
                            <button
                                disabled={processing}
                                className="self-start rounded-md bg-indigo-600 px-4 py-2 text-sm font-medium text-white disabled:opacity-50"
                            >
                                Save
                            </button>
                        )}
                    </>
                )}
            </Form>
        </AppLayout>
    );
}
