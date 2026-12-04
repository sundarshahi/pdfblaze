<?php

declare(strict_types=1);

namespace Pdfblaze\Tests;

use DateTimeImmutable;
use Pdfblaze\Binary;
use Pdfblaze\Certification;
use Pdfblaze\Document;
use Pdfblaze\Engine;
use Pdfblaze\Exception\PdfblazeException;
use Pdfblaze\Exception\RenderException;
use Pdfblaze\Pdfblaze;
use Pdfblaze\Sign;
use Pdfblaze\Signature;
use PHPUnit\Framework\Attributes\Test;
use PHPUnit\Framework\TestCase;

/**
 * Signing finished PDFs, against the pdfblaze binary in PDFBLAZE_BINARY, or the release build of this
 * repository: the PDF is the start of the signed one, and its last signature verifies with
 * OpenSSL where Python and OpenSSL are there.
 */
final class SignTest extends TestCase
{
    private const string FIXTURES = __DIR__.'/../../../tests/signing';

    private const string PASSWORD = 'fagus-test-only';

    private static Engine $engine;

    public static function setUpBeforeClass(): void
    {
        $binary = getenv('PDFBLAZE_BINARY') ?: __DIR__.'/../../../target/release/'.Binary::name();
        if (! is_executable($binary)) {
            self::markTestSkipped("No pdfblaze binary at {$binary}; build it with `cargo build --release`.");
        }
        self::$engine = new Engine($binary, [__DIR__.'/../../../tests/fonts']);
        Pdfblaze::useEngine(self::$engine);
    }

    public static function tearDownAfterClass(): void
    {
        Pdfblaze::useEngine(null);
    }

    private static function invoice(): Document
    {
        return Document::html('<title>Rechnung</title><p>Rechnung 2026-0042</p>')
            ->created(new DateTimeImmutable('2026-11-29T12:00:00Z'));
    }

    private static function pkcs12(string $name = 'rsa.p12'): Signature
    {
        return Signature::fromPkcs12(self::FIXTURES.'/'.$name, self::PASSWORD);
    }

    /**
     * Checks the last signature with OpenSSL through tests/signing/verify.py, where both are there.
     */
    private function assertVerifies(string $pdf): void
    {
        $python = trim((string) shell_exec('command -v python3'));
        $openssl = trim((string) shell_exec('command -v openssl'));
        if ($python === '' || $openssl === '') {
            return;
        }
        $file = tempnam(sys_get_temp_dir(), 'pdfblaze-signed');
        file_put_contents($file, $pdf);
        try {
            exec(escapeshellarg($python).' '.escapeshellarg(self::FIXTURES.'/verify.py').' '.escapeshellarg($file).' 2>&1', $output, $status);
        } finally {
            unlink($file);
        }
        $this->assertSame(0, $status, implode("\n", $output));
    }

    #[Test]
    public function it_signs_a_stored_pdf_as_it_is(): void
    {
        $stored = self::invoice()->render()->bytes();

        $signed = Pdfblaze::sign($stored, self::pkcs12()->reason('Rechnung'))->render();

        $this->assertStringStartsWith($stored, $signed->bytes());
        $this->assertSame(1, $signed->pages());
        $this->assertArrayHasKey('pdf', $signed->timings());
        $this->assertVerifies($signed->bytes());
    }

    #[Test]
    public function it_signs_a_rendered_pdf_and_a_file_again_beside_their_signatures(): void
    {
        $once = Sign::of(self::invoice()->render(), self::pkcs12())->render();
        $file = tempnam(sys_get_temp_dir(), 'pdfblaze-stored');
        file_put_contents($file, $once->bytes());
        try {
            $twice = Pdfblaze::signFile($file, self::pkcs12('ecdsa.p12'))->bytes();
        } finally {
            unlink($file);
        }

        $this->assertStringStartsWith($once->bytes(), $twice);
        $this->assertSame(2, preg_match_all('/\/ByteRange\[/', $twice));
        $this->assertVerifies($twice);
    }

    #[Test]
    public function it_answers_the_questions_of_a_signer_of_its_own(): void
    {
        $key = openssl_pkey_get_private((string) file_get_contents(self::FIXTURES.'/rsa.key'));
        $asked = [];
        $signature = Signature::withSigner(
            certificates: [(string) file_get_contents(self::FIXTURES.'/rsa.pem'), (string) file_get_contents(self::FIXTURES.'/ca.pem')],
            signer: function (string $digest, string $algorithm) use ($key, &$asked): string {
                $asked[] = [strlen($digest), $algorithm];
                openssl_private_encrypt(hex2bin('3031300d060960864801650304020105000420').$digest, $signed, $key);

                return $signed;
            },
        );
        $stored = self::invoice()->render()->bytes();

        $signed = Pdfblaze::sign($stored, $signature->visibleAt(1, 20, 20, 120, 40))->bytes();

        $this->assertSame([[32, Signature::RSA_SHA256]], $asked);
        $this->assertStringStartsWith($stored, $signed);
        $this->assertVerifies($signed);
    }

    #[Test]
    public function it_signs_an_encrypted_pdf_with_one_of_its_passwords(): void
    {
        $stored = self::invoice()->encrypt(userPassword: 'öffnen', ownerPassword: 'ändern')->render()->bytes();

        try {
            Pdfblaze::sign($stored, self::pkcs12())->render();
            $this->fail('An encrypted PDF was signed without its password.');
        } catch (RenderException $exception) {
            $this->assertStringContainsString('password was not given', $exception->getMessage());
        }

        foreach (['öffnen', 'ändern'] as $password) {
            $signed = Pdfblaze::sign($stored, self::pkcs12())->password($password)->render();
            $this->assertStringStartsWith($stored, $signed->bytes());
        }
    }

    #[Test]
    public function it_says_why_it_cannot_sign(): void
    {
        $stored = self::invoice()->render()->bytes();
        $refused = function (Sign $sign, string $why): void {
            try {
                $sign->render();
                $this->fail("Signed although {$why}.");
            } catch (RenderException $exception) {
                $this->assertStringContainsString($why, $exception->getMessage());
            }
        };

        $refused(Pdfblaze::sign($stored, self::pkcs12()->visibleOn('signatur')), '`area`');
        $refused(Pdfblaze::sign($stored, self::pkcs12()->visibleAt(2, 20, 20, 120, 40)), 'not on a page');
        $certified = Pdfblaze::sign($stored, self::pkcs12()->certify(Certification::NoChanges))->bytes();
        $refused(Pdfblaze::sign($certified, self::pkcs12()), 'allow no changes');
        $refused(Pdfblaze::sign('kein PDF', self::pkcs12()), 'cross-reference');

        $this->expectException(PdfblazeException::class);
        $this->expectExceptionMessage('The PDF file `/nowhere.pdf` could not be read.');
        Pdfblaze::signFile('/nowhere.pdf', self::pkcs12());
    }
}
