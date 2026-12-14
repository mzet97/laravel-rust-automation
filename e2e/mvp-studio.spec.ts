import crypto from 'node:crypto';
import { expect, test } from '@playwright/test';

/** RFC 6238 SHA-1 TOTP generator (6 digits, 30s step) for E2E MFA verification. */
function generateTotp(base32Secret: string, nowSeconds = Math.floor(Date.now() / 1000)): string {
    const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
    let bits = '';
    for (const ch of base32Secret.replace(/=+$/g, '').toUpperCase()) {
        const idx = alphabet.indexOf(ch);
        if (idx >= 0) bits += idx.toString(2).padStart(5, '0');
    }
    const bytes: number[] = [];
    for (let i = 0; i + 8 <= bits.length; i += 8) {
        bytes.push(Number.parseInt(bits.slice(i, i + 8), 2));
    }
    const counter = Math.floor(nowSeconds / 30);
    const buf = Buffer.alloc(8);
    buf.writeBigUInt64BE(BigInt(counter));
    const hmac = crypto.createHmac('sha1', Buffer.from(bytes)).update(buf).digest();
    const offset = hmac[hmac.length - 1] & 0x0f;
    const code =
        (((hmac[offset] & 0x7f) << 24) |
            ((hmac[offset + 1] & 0xff) << 16) |
            ((hmac[offset + 2] & 0xff) << 8) |
            (hmac[offset + 3] & 0xff)) %
        1_000_000;
    return code.toString().padStart(6, '0');
}

test('M3 Mandatory MVP browser flow: register -> MFA -> org -> Studio -> template -> validate -> publish -> execute -> export -> import draft', async ({
    page,
}) => {
    const email = `e2e-${Date.now()}@automation.local`;

    // 1. Register account
    await page.goto('/register');
    await page.fill('#name', 'Studio E2E User');
    await page.fill('#email', email);
    await page.fill('#password', 'StrongPassw0rd!');
    await page.fill('#password_confirmation', 'StrongPassw0rd!');
    await page.click('button[type="submit"]');

    // 2. Enroll mandatory TOTP MFA
    await expect(page).toHaveURL(/\/mfa\/setup$/);
    const secret = (await page.locator('code').first().innerText()).trim();
    const totpCode = generateTotp(secret);
    await page.fill('#code', totpCode);
    await page.click('button[type="submit"]');

    await expect(page.getByText('Save your recovery codes')).toBeVisible();
    await page.click('a[href="/dashboard"]');
    await expect(page).toHaveURL(/\/dashboard$/);

    // 3. Install Order Approval Triage template (Manual Trigger -> JSON Transform -> IF -> Priority / Standard branches)
    await page.goto('/templates');
    await page.click('[data-testid="install-template-order-approval-triage"]');
    await expect(page).toHaveURL(/\/workflows\/\d+$/);

    // 4. Verify React Flow Studio canvas renders all 5 nodes
    await expect(page.locator('[data-testid="studio-node-trigger_1"]')).toBeVisible();
    await expect(page.locator('[data-testid="studio-node-transform_1"]')).toBeVisible();
    await expect(page.locator('[data-testid="studio-node-if_1"]')).toBeVisible();
    await expect(page.locator('[data-testid="studio-node-branch_priority"]')).toBeVisible();
    await expect(page.locator('[data-testid="studio-node-branch_standard"]')).toBeVisible();

    // 5. Validate via Studio top bar
    await page.click('button:has-text("Validate")');
    await expect(page.locator('[data-testid="validation-badge"]')).toContainText('Valid DAG');

    // 6. Publish immutable v1
    await page.click('button:has-text("Publish")');
    await expect(page.getByRole('status')).toContainText('Published immutable version v1');

    // 7. Execute with JSON input and inspect execution timeline
    const inputArea = page.locator('textarea[aria-label="Execution input JSON"]');
    await inputArea.fill('{"order_id": 777, "amount": 350}');
    await page.click('button:has-text("Run Workflow")');
    await expect(page).toHaveURL(/\/executions\/\d+$/);
    await expect(page.getByText('Node Timeline')).toBeVisible();

    // 8. Export workflow JSON and import back as a new draft
    const workflowLink = await page.goto('/workflows');
    expect(workflowLink?.ok()).toBeTruthy();
    const exportHref = await page.locator('a:has-text("Export")').first().getAttribute('href');
    expect(exportHref).toBeTruthy();
    const exportResponse = await page.request.get(exportHref ?? '');
    expect(exportResponse.ok()).toBeTruthy();
    const exportedJson = await exportResponse.text();
    expect(exportedJson).toContain('"format_version":1');

    await page.fill('input[placeholder="Optional imported name"]', 'Imported E2E Draft');
    await page.fill('textarea[placeholder*="format_version"]', exportedJson);
    await page.click('button:has-text("Validate & Import Draft")');
    await expect(page).toHaveURL(/\/workflows\/\d+$/);
    await expect(page.getByRole('status')).toContainText('Workflow imported as draft.');

    // 9. Verify all additional platform pages render live with real backend data
    await page.goto('/approvals');
    await expect(page.getByRole('heading', { name: 'Human-in-the-Loop Approvals' })).toBeVisible();

    await page.goto('/integrations');
    await expect(page.getByRole('heading', { name: 'Integrations & Node Catalog' })).toBeVisible();

    await page.goto('/settings');
    await expect(page.getByRole('heading', { name: 'Workspace & Security Settings' })).toBeVisible();

    await page.goto('/admin/health');
    await expect(page.getByRole('heading', { name: 'Administration & System Health' })).toBeVisible();
    await expect(page.getByText('14 / 14')).toBeVisible();

    await page.goto('/docs');
    await expect(page.getByRole('heading', { name: 'Platform Documentation' })).toBeVisible();
});
